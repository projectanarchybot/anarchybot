//! The sites a bot may open, checked the same way for the browser and for the tools that fetch.

/// Whether an address is of one of these sites, or under one of them. One that cannot be read
/// without doubt is of none.
#[must_use]
pub fn allows_site(sites: &[String], url: &str) -> bool {
    url == "about:blank"
        || host_of(url).is_some_and(|host| sites.iter().any(|site| covers(site, &host)))
}

/// Whether two addresses are of one site: the same name with `www.` or another part in front of
/// it is not another one.
pub(crate) fn same_site(one: &str, other: &str) -> bool {
    let name = |url| {
        let host = host_of(url)?;
        Some(host.strip_prefix("www.").unwrap_or(&host).to_owned())
    };
    name(one)
        .zip(name(other))
        .is_some_and(|(one, other)| covers(&one, &other) || covers(&other, &one))
}

/// The site a person typed, as it is kept and compared. `None` when it names none.
#[must_use]
pub fn site_named(typed: &str) -> Option<String> {
    let typed = typed.trim();
    let host = if typed.contains("://") {
        host_of(typed)?
    } else {
        host_of(&format!("https://{typed}"))?
    };
    let host = host.strip_prefix("www.").unwrap_or(&host).to_owned();
    (host.contains(['.', ':']) || host == "localhost").then_some(host)
}

/// The host of a web address, as a browser reads it: what follows a backslash is not of it, and
/// one with a name before an `@`, or with anything a browser would drop or decode, is refused.
pub(crate) fn host_of(url: &str) -> Option<String> {
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let authority = after_scheme(url)?.split(['/', '?', '#', '\\']).next()?;
    let host = match authority.strip_prefix('[') {
        Some(address) => {
            let (address, port) = address.split_once(']')?;
            is_port(port.strip_prefix(':').unwrap_or(port)).then_some(address)?
        }
        None => match authority.split_once(':') {
            Some((host, port)) => is_port(port).then_some(host)?,
            None => authority,
        },
    };
    let host = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    let is_name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':');
    (!host.is_empty() && host.chars().all(is_name)).then_some(host)
}

/// What follows the scheme of a web address. `None` for any other kind of address.
pub(crate) fn after_scheme(url: &str) -> Option<&str> {
    let (scheme, rest) = url.split_once("://")?;
    matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https").then_some(rest)
}

fn is_port(port: &str) -> bool {
    port.bytes().all(|byte| byte.is_ascii_digit())
}

/// An address in numbers has nothing under it.
pub(crate) fn covers(site: &str, host: &str) -> bool {
    let numbers = site.contains(':') || site.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    host == site
        || !numbers
            && host
                .strip_suffix(site)
                .is_some_and(|under| under.ends_with('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allowed(url: &str) -> bool {
        let sites = ["banco.example", "10.1.2.3"].map(str::to_owned);
        allows_site(&sites, url)
    }

    #[test]
    fn only_the_site_and_what_is_under_it_is_opened() {
        for url in [
            "https://banco.example",
            "https://BANCO.example./conta?x=1",
            "http://app.banco.example:8443/a",
            "https://10.1.2.3/",
            "about:blank",
        ] {
            assert!(allowed(url), "{url}");
        }
        for url in [
            "https://outro.example",
            "https://banco.example.outro.example",
            "https://outrobanco.example",
            "https://banco.example@outro.example/",
            "https://outro.example\\@banco.example/",
            "https://outro.example/?https://banco.example",
            "https://outro.example#@banco.example",
            "https://ban\tco.example",
            "https://banco%2eexample",
            "https://bаnco.example",
            // The same address in other numbers is another name.
            "http://167838211/",
            "http://0x0a.1.2.3/",
            "http://x.10.1.2.3/",
            "http://[::1]/",
            "file:///etc/passwd",
            "data:text/html,oi",
            "javascript:alert(1)",
            "banco.example",
            "",
        ] {
            assert!(!allowed(url), "{url}");
        }
    }

    #[test]
    fn another_address_of_a_site_is_the_same_site() {
        for other in [
            "http://loja.example/b",
            "https://www.loja.example:8443",
            "https://m.LOJA.example./",
        ] {
            assert!(same_site("https://loja.example/a", other), "{other}");
        }
        for other in [
            "https://outraloja.example",
            "https://loja.example.outro",
            "",
        ] {
            assert!(!same_site("https://loja.example/a", other), "{other}");
        }
        assert!(!same_site("http://localhost/a", "http://127.0.0.1/a"));
    }

    #[test]
    fn what_a_person_types_becomes_the_name_of_a_site() {
        for (typed, site) in [
            (" https://www.Banco.example/entrar ", "banco.example"),
            ("loja.example", "loja.example"),
            ("10.1.2.3:8080", "10.1.2.3"),
            ("localhost", "localhost"),
        ] {
            assert_eq!(site_named(typed).as_deref(), Some(site), "{typed}");
        }
        for typed in ["", "banco", "meu banco.example", "ftp://x.example"] {
            assert_eq!(site_named(typed), None, "{typed}");
        }
    }
}
