//! Where the servers of an address are, when its provider is not one of the known: what the domain
//! publishes in the DNS (RFC 6186 and RFC 6764), then the configuration mail programs read
//! (<https://wiki.mozilla.org/Thunderbird:Autoconfiguration>), then the usual names. Only the
//! domain is ever sent to anybody, and no password: that goes later, once the certificate of the
//! server is checked.

use std::time::Duration;

use super::{Endpoint, line::Lines};
use crate::{Address, Fetcher, dns};

/// How long each place that may say is given.
const PATIENCE: Duration = Duration::from_secs(5);
/// A configuration is far smaller.
const LARGEST: usize = 64 * 1024;
/// The database of the configurations of the providers, asked by domain.
const DATABASE: &str = "https://autoconfig.thunderbird.net/v1.1";

/// The IMAP and SMTP servers of a domain.
pub async fn found_servers(fetcher: &Fetcher, domain: &str) -> Option<(Endpoint, Endpoint)> {
    let published = published(domain).await;
    if published.is_some() {
        return published;
    }
    if let Some(configured) = configured(fetcher, domain).await {
        return Some(configured);
    }
    // By the usual names, the first that answers.
    let imap = answering(domain, &[("imap", 993), ("mail", 993)]).await?;
    let usual = [("smtp", 465), ("mail", 465), ("smtp", 587), ("mail", 587)];
    let smtp = answering(domain, &usual).await?;
    Some((imap, smtp))
}

/// The calendar servers an address of this domain may be at, the likeliest first.
pub async fn calendar_addresses(domain: &str) -> Vec<String> {
    const KNOWN: [(&str, &str); 7] = [
        ("icloud.com", "https://caldav.icloud.com/"),
        ("me.com", "https://caldav.icloud.com/"),
        ("fastmail.com", "https://caldav.fastmail.com/"),
        ("yahoo.com", "https://caldav.calendar.yahoo.com/"),
        ("yahoo.com.br", "https://caldav.calendar.yahoo.com/"),
        ("zoho.com", "https://calendar.zoho.com/"),
        ("uol.com.br", "https://caldav.uol.com.br/"),
    ];
    let known = KNOWN
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(domain));
    if let Some((_, address)) = known {
        return vec![(*address).to_owned()];
    }
    let mut addresses = Vec::new();
    if let Some(at) = service("_caldavs._tcp", domain).await {
        addresses.push(format!("https://{}:{}/", at.host, at.port));
    }
    // Each is also asked at its well known place.
    addresses.push(format!("https://{domain}/"));
    addresses.push(format!("https://caldav.{domain}/"));
    addresses
}

/// Whether a name is the domain or inside it. One published elsewhere is not followed without
/// the person's word (RFC 6186, section 6), which is never asked: it is passed over.
fn within(domain: &str, host: &str) -> bool {
    let (domain, host) = (domain.to_ascii_lowercase(), host.to_ascii_lowercase());
    host == domain || host.ends_with(&format!(".{domain}"))
}

async fn service(name: &str, domain: &str) -> Option<Endpoint> {
    let records = dns::services(&format!("{name}.{domain}")).await;
    let found = records.into_iter().find(|(host, _)| within(domain, host))?;
    Some(Endpoint {
        host: found.0,
        port: found.1,
    })
}

async fn published(domain: &str) -> Option<(Endpoint, Endpoint)> {
    let imap = service("_imaps._tcp", domain).await?;
    let smtp = match service("_submissions._tcp", domain).await {
        Some(smtp) => smtp,
        None => service("_submission._tcp", domain).await?,
    };
    Some((imap, smtp))
}

async fn configured(fetcher: &Fetcher, domain: &str) -> Option<(Endpoint, Endpoint)> {
    let fetcher = fetcher.glancing(PATIENCE, LARGEST);
    let mut places = vec![
        format!("https://autoconfig.{domain}/mail/config-v1.1.xml"),
        format!("https://{domain}/.well-known/autoconfig/mail/config-v1.1.xml"),
        format!("{DATABASE}/{domain}"),
    ];
    // Mail of a domain of one's own is often kept by a provider, which its MX names.
    if let Some(keeper) = dns::mail_keeper(domain).await {
        places.push(format!("{DATABASE}/{}", registered(&keeper)));
    }
    for place in places {
        let Ok(address) = Address::parse(&place) else {
            continue;
        };
        let Ok(bytes) = fetcher.bytes(&address).await else {
            continue;
        };
        let read = read_configuration(&String::from_utf8_lossy(&bytes), domain);
        if read.is_some() {
            return read;
        }
    }
    None
}

/// The part of a name that someone registered: `google.com` of `aspmx.l.google.com`.
fn registered(host: &str) -> String {
    let labels: Vec<_> = host.trim_end_matches('.').split('.').collect();
    // Under a country, the second part from the end is often a kind, as `com.br`.
    let of_a_country = labels.len() > 2
        && labels[labels.len() - 1].len() == 2
        && labels[labels.len() - 2].len() <= 3;
    let kept = if of_a_country { 3 } else { 2 };
    labels[labels.len().saturating_sub(kept)..].join(".")
}

fn read_configuration(xml: &str, domain: &str) -> Option<(Endpoint, Endpoint)> {
    let server = |tag: &str, kind: &str| {
        let close = format!("</{tag}>");
        let named = format!("type=\"{kind}\"");
        xml.split(&format!("<{tag} ")).skip(1).find_map(|rest| {
            let block = rest.split(&close).next()?;
            let value = |name: &str| {
                let after = block.split(&format!("<{name}>")).nth(1)?;
                Some(after.split('<').next()?.trim())
            };
            let safe = matches!(value("socketType")?, "SSL" | "STARTTLS");
            let head = block.split('>').next()?;
            (head.contains(&named) && safe).then_some(Endpoint {
                host: value("hostname")?.replace("%EMAILDOMAIN%", domain),
                port: value("port")?.parse().ok()?,
            })
        })
    };
    Some((
        server("incomingServer", "imap")?,
        server("outgoingServer", "smtp")?,
    ))
}

/// The first of the usual names that takes a connection. On the ports encrypted from the start,
/// its certificate is checked by that.
async fn answering(domain: &str, usual: &[(&str, u16)]) -> Option<Endpoint> {
    for (name, port) in usual {
        let at = Endpoint {
            host: format!("{name}.{domain}"),
            port: *port,
        };
        if Lines::connect(&at, true).await.is_ok() {
            return Some(at);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::*;

    #[test]
    fn a_configuration_gives_the_encrypted_servers() -> Result<()> {
        let xml = r#"<clientConfig><emailProvider id="exemplo.com">
            <incomingServer type="pop3"><hostname>pop.exemplo.com</hostname><port>995</port><socketType>SSL</socketType></incomingServer>
            <incomingServer type="imap"><hostname>imap.%EMAILDOMAIN%</hostname><port>143</port><socketType>plain</socketType></incomingServer>
            <incomingServer type="imap"><hostname>imap.%EMAILDOMAIN%</hostname><port>993</port><socketType>SSL</socketType></incomingServer>
            <outgoingServer type="smtp"><hostname>smtp.exemplo.com</hostname><port>587</port><socketType>STARTTLS</socketType></outgoingServer>
            </emailProvider></clientConfig>"#;
        let (imap, smtp) =
            read_configuration(xml, "exemplo.com").ok_or_else(|| anyhow::anyhow!("none"))?;
        ensure!((imap.host.as_str(), imap.port) == ("imap.exemplo.com", 993));
        ensure!((smtp.host.as_str(), smtp.port) == ("smtp.exemplo.com", 587));
        ensure!(read_configuration("<html></html>", "exemplo.com").is_none());
        Ok(())
    }

    #[test]
    fn only_names_of_the_domain_are_followed_from_the_dns() {
        assert!(within("exemplo.com", "imap.Exemplo.com"));
        assert!(within("exemplo.com", "exemplo.com"));
        assert!(!within("exemplo.com", "imap.exemplo.com.invasor.net"));
        assert!(!within("exemplo.com", "outroexemplo.com"));
        assert_eq!(registered("aspmx.l.google.com."), "google.com");
        assert_eq!(registered("mx.provedor.com.br"), "provedor.com.br");
    }
}
