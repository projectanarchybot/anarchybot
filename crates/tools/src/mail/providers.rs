//! The servers of the most common providers, so that only the address and the password are typed.

use super::Endpoint;

struct Provider {
    domains: &'static [&'static str],
    imap: &'static str,
    smtp: &'static str,
    smtp_port: u16,
    /// Known to keep by itself a copy of what is sent through it, so none is looked for. The
    /// others are asked, and are given one only when they have none.
    keeps_sent: bool,
}

const PROVIDERS: &[Provider] = &[
    Provider {
        domains: &["gmail.com", "googlemail.com"],
        imap: "imap.gmail.com",
        smtp: "smtp.gmail.com",
        smtp_port: 465,
        keeps_sent: true,
    },
    Provider {
        domains: &["outlook.com", "outlook.com.br", "hotmail.com", "live.com"],
        imap: "outlook.office365.com",
        smtp: "smtp-mail.outlook.com",
        smtp_port: 587,
        keeps_sent: true,
    },
    Provider {
        domains: &["yahoo.com", "yahoo.com.br"],
        imap: "imap.mail.yahoo.com",
        smtp: "smtp.mail.yahoo.com",
        smtp_port: 465,
        keeps_sent: true,
    },
    Provider {
        domains: &["icloud.com", "me.com", "mac.com"],
        imap: "imap.mail.me.com",
        smtp: "smtp.mail.me.com",
        smtp_port: 587,
        keeps_sent: false,
    },
    Provider {
        domains: &["fastmail.com"],
        imap: "imap.fastmail.com",
        smtp: "smtp.fastmail.com",
        smtp_port: 465,
        keeps_sent: false,
    },
    Provider {
        domains: &["zoho.com"],
        imap: "imap.zoho.com",
        smtp: "smtp.zoho.com",
        smtp_port: 465,
        keeps_sent: false,
    },
    Provider {
        domains: &["uol.com.br"],
        imap: "imap.uol.com.br",
        smtp: "smtps.uol.com.br",
        smtp_port: 587,
        keeps_sent: false,
    },
];

/// The IMAP and SMTP servers of an address, when its provider is known.
#[must_use]
pub fn known_servers(address: &str) -> Option<(Endpoint, Endpoint)> {
    let (_, domain) = address.rsplit_once('@')?;
    let found = PROVIDERS.iter().find(|one| {
        one.domains
            .iter()
            .any(|known| known.eq_ignore_ascii_case(domain))
    })?;
    let imap = Endpoint {
        host: found.imap.to_owned(),
        port: 993,
    };
    let smtp = Endpoint {
        host: found.smtp.to_owned(),
        port: found.smtp_port,
    };
    Some((imap, smtp))
}

/// Whether what is sent through this server is known to be kept by it among the sent ones.
#[must_use]
pub fn keeps_sent(smtp: &str) -> bool {
    PROVIDERS
        .iter()
        .any(|one| one.keeps_sent && one.smtp.eq_ignore_ascii_case(smtp))
}
