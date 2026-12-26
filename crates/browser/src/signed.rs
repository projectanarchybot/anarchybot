//! What each folder of the browser is signed in to, told by the names of the sites its cookies are
//! of, and how one is left. What a cookie holds is never read out of here.

use std::{
    collections::BTreeSet,
    net::IpAddr,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};

use crate::{
    BrowserError,
    cdp::Cdp,
    pool::{Browsers, Running, lock},
    profile::Profile,
    sites::{covers, host_of},
};

/// What one folder is signed in to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedIn {
    pub profile: String,
    pub sites: Vec<String>,
    /// Those a page is open at, which are being used now.
    pub open: Vec<String>,
}

/// A way in lasts longer than this: what ends sooner is of the visit.
const OF_THE_VISIT: Duration = Duration::from_secs(60 * 60);
/// Cookies every visitor gets, signed in or not: of what tells people from programs, and of what
/// shares the work between machines.
const OF_EVERY_VISITOR: [&str; 6] = [
    "__cf_bm",
    "cf_clearance",
    "_GRECAPTCHA",
    "AWSALB",
    "AWSALBCORS",
    "VISITOR_INFO1_LIVE",
];

/// The host a cookie is of, as a site is named.
fn host_named(cookie: &Value) -> Option<&str> {
    let domain = cookie["domain"].as_str()?.trim_start_matches('.');
    Some(domain.strip_prefix("www.").unwrap_or(domain))
}

/// Whether a cookie is of the kind that keeps someone signed in: one no script of the page reads,
/// kept for more than a visit.
fn keeps_in(cookie: &Value, now: f64) -> bool {
    let lasts = cookie["expires"].as_f64().unwrap_or_default() - now;
    let name = cookie["name"].as_str().unwrap_or_default();
    cookie["httpOnly"] == true
        && cookie["session"] != true
        && lasts > OF_THE_VISIT.as_secs_f64()
        && !OF_EVERY_VISITOR.contains(&name)
}

/// The sites these cookies keep someone in at, a part of a site counted with it.
fn sites_of(cookies: &[Value], now: f64) -> Vec<String> {
    let hosts: BTreeSet<&str> = cookies
        .iter()
        .filter(|cookie| keeps_in(cookie, now))
        .filter_map(host_named)
        .collect();
    hosts
        .iter()
        .filter(|host| !hosts.iter().any(|one| one != *host && covers(one, host)))
        .map(|host| (*host).to_owned())
        .collect()
}

async fn cookies(cdp: &Cdp) -> Result<Vec<Value>, BrowserError> {
    let mut answer = cdp.call(None, "Storage.getCookies", json!({})).await?;
    match answer["cookies"].take() {
        Value::Array(cookies) => Ok(cookies),
        _ => Ok(Vec::new()),
    }
}

/// What a running browser is signed in to. `None` when it does not answer: what was kept of it
/// stays as it is.
pub(crate) async fn read(running: &Running) -> Option<SignedIn> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    let sites = sites_of(&cookies(&running.cdp).await.ok()?, now.as_secs_f64());
    let targets = running.cdp.call(None, "Target.getTargets", json!({})).await;
    let targets = targets.ok()?;
    let pages: Vec<String> = targets["targetInfos"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|target| target["type"] == "page")
        .filter_map(|target| host_of(target["url"].as_str()?))
        .collect();
    let open = sites
        .iter()
        .filter(|site| pages.iter().any(|host| covers(site, host)))
        .cloned()
        .collect();
    Some(SignedIn {
        profile: running.key.clone(),
        sites,
        open,
    })
}

/// Erases, in one page of its own, the cookies and all else kept of the site, or of every site.
async fn erase(cdp: &Cdp, site: Option<&str>) -> Result<(), BrowserError> {
    let theirs: Vec<Value> = cookies(cdp)
        .await?
        .into_iter()
        .filter(|cookie| {
            let host = host_named(cookie);
            host.is_some_and(|host| site.is_none_or(|site| covers(site, host)))
        })
        .collect();
    let blank = json!({"url": "about:blank"});
    let target = cdp.call(None, "Target.createTarget", blank).await?;
    let id = &target["targetId"];
    let attach = json!({"targetId": id, "flatten": true});
    let attached = cdp.call(None, "Target.attachToTarget", attach).await?;
    let session = attached["sessionId"].as_str();
    let mut hosts: BTreeSet<&str> = theirs.iter().filter_map(host_named).collect();
    hosts.extend(site);
    for cookie in &theirs {
        let mut gone = json!({
            "name": cookie["name"],
            "domain": cookie["domain"],
            "path": cookie["path"],
        });
        if let Some(partition) = cookie.get("partitionKey") {
            gone["partitionKey"] = partition.clone();
        }
        cdp.call(session, "Network.deleteCookies", gone).await?;
    }
    for host in hosts {
        // A number is no name to put "www." before: the browser refuses such an address.
        let numbered = host.starts_with('[') || host.parse::<IpAddr>().is_ok();
        let www = (!numbered).then(|| format!("https://www.{host}"));
        for origin in std::iter::once(format!("https://{host}")).chain(www) {
            let data = json!({"origin": origin, "storageTypes": "all"});
            cdp.call(session, "Storage.clearDataForOrigin", data)
                .await?;
        }
    }
    let close = json!({"targetId": id});
    cdp.call(None, "Target.closeTarget", close).await?;
    Ok(())
}

impl Browsers {
    /// What each folder was last seen signed in to: those closed since the last time this was
    /// asked, and those that run.
    pub async fn take_signed(&self) -> Vec<SignedIn> {
        let running = self.running.lock().await;
        let mut found = std::mem::take(&mut *lock(&self.left));
        for one in running.values() {
            if let Some(signed) = read(one).await {
                found.push(signed);
            }
        }
        found
    }

    /// Leaves a site, or every site, in one folder, which is opened for it when closed.
    ///
    /// # Errors
    ///
    /// When the browser cannot be started or does not do it.
    pub async fn leave(&self, key: &str, site: Option<&str>) -> Result<(), BrowserError> {
        // Held throughout, so that no use starts a second browser on the same folder.
        let running = self.running.lock().await;
        if let Some(one) = running.get(key) {
            let _busy = one.busy();
            return erase(&one.cdp, site).await;
        }
        let opened = std::sync::Arc::new(self.start(key, &Profile::default()).await?);
        let erased = erase(&opened.cdp, site).await;
        self.end(&opened).await;
        erased
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};
    use serde_json::{Value, json};

    use super::sites_of;

    fn cookie(domain: &str, name: &str, http_only: bool, expires: f64) -> Value {
        json!({
            "domain": domain, "name": name, "httpOnly": http_only,
            "expires": expires, "session": expires < 0.0,
        })
    }

    /// Catches a visit taken for a way in, and one site listed once for each of its parts.
    #[test]
    fn only_what_keeps_someone_in_names_a_site() -> Result<()> {
        let far = 1_000_000.0;
        let cookies = [
            cookie(".loja.example", "sid", true, far),
            cookie("conta.loja.example", "sid", true, far),
            cookie("www.banco.example", "auth", true, far),
            cookie("jornal.example", "theme", false, far),
            cookie("mapa.example", "sid", true, -1.0),
            cookie("foto.example", "sid", true, 600.0),
            cookie("guarda.example", "__cf_bm", true, far),
        ];
        ensure!(sites_of(&cookies, 0.0) == ["banco.example", "loja.example"]);
        Ok(())
    }
}
