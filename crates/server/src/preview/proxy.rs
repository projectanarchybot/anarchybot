//! Passes what the browser asks on to the app, and what the app answers back, a piece at a time.
//! Nothing of the server goes to the app, and the app sets nothing in the name of the server.

use std::{sync::Arc, time::Duration};

use axum::{
    Router,
    body::Body,
    extract::{Request, State},
    http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use hyper::{client::conn::http1, upgrade};
use hyper_util::rt::TokioIo;
use tokio::{io::copy_bidirectional, time::timeout};

use super::{ENTER, Grant, OUR_COOKIES, Preview, connect};

/// How long the app has to begin its answer. One being built may take long.
const ANSWER_WITHIN: Duration = Duration::from_secs(5 * 60);
/// About one connection, not about what is sent.
const HOP_BY_HOP: [&str; 7] = [
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "proxy-connection",
    "te",
    "trailer",
    "transfer-encoding",
];

pub(crate) fn router(preview: Arc<Preview>) -> Router {
    Router::new().fallback(pass).with_state(preview)
}

fn refuse(status: StatusCode, why: &'static str) -> Response {
    (status, why).into_response()
}

async fn pass(State(preview): State<Arc<Preview>>, mut request: Request) -> Response {
    let Some((server, origin)) = preview.asked(request.headers()) else {
        return refuse(StatusCode::FORBIDDEN, "Unknown host.");
    };
    if request.uri().path() == ENTER {
        return enter(&preview, origin, request.uri());
    }
    let Some(grant) = preview.grant(request.headers()) else {
        return refuse(
            StatusCode::UNAUTHORIZED,
            "Open the preview from the screen of anarchy.",
        );
    };
    let headers = request.headers();
    if request.method() == Method::CONNECT {
        return refuse(StatusCode::METHOD_NOT_ALLOWED, "No tunnels.");
    }
    // One would stay to answer in the place of every app shown here afterwards.
    if headers.contains_key("service-worker") {
        return refuse(StatusCode::FORBIDDEN, "No service workers in the preview.");
    }
    // Pages of other ports of this machine are of the same site, and their cookies go along.
    let changes = !matches!(*request.method(), Method::GET | Method::HEAD)
        || headers.contains_key(header::UPGRADE);
    let foreign = headers
        .get(header::ORIGIN)
        .is_some_and(|from| from != origin);
    if changes && foreign {
        return refuse(StatusCode::FORBIDDEN, "Unknown origin.");
    }
    let frames = format!("frame-ancestors {server}");
    let from_browser = request
        .headers()
        .contains_key(header::UPGRADE)
        .then(|| upgrade::on(&mut request));
    let asked = for_app(request, origin, grant.port);
    let answered = grant.stop.run_until_cancelled(send(asked, &grant)).await;
    let mut answer = match answered {
        Some(Ok(answer)) => answer,
        _ => return refuse(StatusCode::BAD_GATEWAY, "The app did not answer."),
    };
    if answer.status() == StatusCode::SWITCHING_PROTOCOLS {
        let Some(from_browser) = from_browser else {
            return refuse(StatusCode::BAD_GATEWAY, "The app did not answer.");
        };
        let from_app = upgrade::on(&mut answer);
        let stop = grant.stop.clone();
        tokio::spawn(async move {
            stop.run_until_cancelled(async {
                if let (Ok(browser), Ok(app)) = tokio::join!(from_browser, from_app) {
                    // Failing means one of the two ends closed.
                    let _ = copy_bidirectional(&mut TokioIo::new(browser), &mut TokioIo::new(app))
                        .await;
                }
            })
            .await;
        });
    }
    let (mut parts, body) = answer.into_parts();
    if !for_browser(&mut parts.headers, &frames, grant.port) {
        return refuse(
            StatusCode::BAD_GATEWAY,
            "The app sends the browser to another address, which the preview does not follow.",
        );
    }
    Response::from_parts(parts, Body::new(body))
}

fn enter(preview: &Preview, origin: &str, uri: &Uri) -> Response {
    let redeemed = uri
        .query()
        .and_then(|query| query.strip_prefix("ticket="))
        .and_then(|ticket| preview.redeem(ticket, origin));
    let Some((cookie, path)) = redeemed else {
        return refuse(StatusCode::UNAUTHORIZED, "This address was already used.");
    };
    let headers = [
        (header::SET_COOKIE, cookie),
        (header::LOCATION, path),
        (header::CACHE_CONTROL, "no-store".to_owned()),
        (header::REFERRER_POLICY, "no-referrer".to_owned()),
    ];
    (StatusCode::SEE_OTHER, headers).into_response()
}

/// The request as the app gets it: asked of this machine, without anything of the server.
fn for_app(request: Request, origin: &str, port: u16) -> Request {
    let (mut parts, body) = request.into_parts();
    // Only the path: a whole address in the request line names nobody else.
    let path = parts.uri.path_and_query().cloned();
    parts.uri = path.map(Uri::from).unwrap_or_default();
    let headers = &mut parts.headers;
    drop_hop_by_hop(headers);
    let here = format!("localhost:{port}");
    if headers
        .get(header::ORIGIN)
        .is_some_and(|from| from == origin)
    {
        set(headers, header::ORIGIN, &format!("http://{here}"));
    }
    set(headers, header::HOST, &here);
    headers.remove(header::REFERER);
    let cookies: Vec<_> = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .map(str::trim)
        .filter(|pair| !is_ours(pair))
        .collect();
    let cookies = cookies.join("; ");
    headers.remove(header::COOKIE);
    if !cookies.is_empty() {
        set(headers, header::COOKIE, &cookies);
    }
    Request::from_parts(parts, body)
}

async fn send(
    request: Request,
    grant: &Grant,
) -> Result<axum::http::Response<hyper::body::Incoming>, ()> {
    let stream = connect(grant.port).await.ok_or(())?;
    let (mut sender, connection) = http1::handshake(TokioIo::new(stream)).await.map_err(drop)?;
    let stop = grant.stop.clone();
    // It goes on while the answer is read, and until then or until the grant ends.
    tokio::spawn(async move {
        // Failing means the app closed it, which whoever reads the answer learns.
        let _ = stop.run_until_cancelled(connection.with_upgrades()).await;
    });
    let answer = timeout(ANSWER_WITHIN, sender.send_request(request)).await;
    answer.map_err(drop)?.map_err(drop)
}

/// Makes the answer of the app safe to hand to the browser. `false` when it sends it elsewhere.
fn for_browser(headers: &mut HeaderMap, frames: &str, port: u16) -> bool {
    drop_hop_by_hop(headers);
    if let Some(location) = headers.get(header::LOCATION) {
        let Some(path) = location.to_str().ok().and_then(|to| stays(to, port)) else {
            return false;
        };
        set(headers, header::LOCATION, &path);
    }
    // Another way of sending the browser elsewhere.
    headers.remove(header::REFRESH);
    let kept: Vec<_> = headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .filter_map(cookie_of_app)
        .collect();
    headers.remove(header::SET_COOKIE);
    for cookie in kept {
        if let Ok(value) = HeaderValue::from_str(&cookie) {
            headers.append(header::SET_COOKIE, value);
        }
    }
    // Only the screen of the server frames it, whatever the app says of frames.
    headers.remove(header::X_FRAME_OPTIONS);
    if let Ok(value) = HeaderValue::from_str(frames) {
        headers.append(header::CONTENT_SECURITY_POLICY, value);
    }
    true
}

/// Where the app sends the browser, as a path of the preview, when that stays in the app.
fn stays(to: &str, port: u16) -> Option<String> {
    let local = ["localhost", "127.0.0.1", "[::1]"]
        .iter()
        .find_map(|name| to.strip_prefix(&format!("http://{name}:{port}")));
    // What follows the port has to be of the path: `:51730` and `:5173@host` are other addresses.
    let path = match local {
        Some(rest) if rest.is_empty() || rest.starts_with(['/', '?', '#']) => rest,
        Some(_) => return None,
        None => to,
    };
    if path.is_empty() {
        return Some("/".to_owned());
    }
    // `//host` and `\\host` are other addresses, and so is anything with a scheme.
    let elsewhere = path.starts_with("//")
        || path.contains('\\')
        || path
            .split(['/', '?', '#'])
            .next()
            .is_some_and(|first| first.contains(':'));
    (!elsewhere).then(|| path.to_owned())
}

/// A cookie of the app, held to its own origin. `None` for one in a name of the server.
fn cookie_of_app(cookie: &str) -> Option<String> {
    if is_ours(cookie) {
        return None;
    }
    let kept: Vec<_> = cookie
        .split(';')
        .filter(|part| {
            let name = part.split('=').next().unwrap_or_default().trim();
            !name.eq_ignore_ascii_case("domain")
        })
        .collect();
    Some(kept.join(";"))
}

/// Whether a `name=value` is of a cookie of a server of this kind.
fn is_ours(pair: &str) -> bool {
    let name = pair.split('=').next().unwrap_or_default().trim();
    name.to_ascii_lowercase().starts_with(OUR_COOKIES)
}

/// Keeps what asks for another protocol: `Connection` and `Upgrade` go on only together.
fn drop_hop_by_hop(headers: &mut HeaderMap) {
    for name in HOP_BY_HOP {
        headers.remove(name);
    }
    if headers.contains_key(header::UPGRADE) {
        set(headers, header::CONNECTION, "upgrade");
    } else {
        headers.remove(header::CONNECTION);
    }
}

fn set(headers: &mut HeaderMap, name: HeaderName, value: &str) {
    match HeaderValue::from_str(value) {
        Ok(value) => drop(headers.insert(name, value)),
        Err(_) => drop(headers.remove(name)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_redirect_stays_in_the_app_or_is_refused() {
        for (to, path) in [
            ("/login?next=/a", "/login?next=/a"),
            ("next", "next"),
            ("http://localhost:5173/in", "/in"),
            ("http://127.0.0.1:5173", "/"),
        ] {
            assert_eq!(stays(to, 5173).as_deref(), Some(path), "{to}");
        }
        for to in [
            "https://evil.example/",
            "//evil.example",
            "/\\evil.example",
            "http://localhost:4317/",
            "http://localhost:51730/",
            "http://localhost:5173@evil.example/",
            "javascript:alert(1)",
        ] {
            assert_eq!(stays(to, 5173), None, "{to}");
        }
    }

    #[test]
    fn the_app_sets_no_cookie_of_the_server_and_none_of_a_whole_domain() {
        assert_eq!(cookie_of_app("anarchy-1a=x; Path=/"), None);
        assert_eq!(cookie_of_app(" Anarchy-preview-1a =x"), None);
        assert_eq!(
            cookie_of_app("id=1; Domain=example.com; HttpOnly").as_deref(),
            Some("id=1; HttpOnly")
        );
    }
}
