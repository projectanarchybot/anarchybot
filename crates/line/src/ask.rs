//! What a home asks the site of the accounts for one of its pages, in the fragment of the address,
//! which browsers do not send to servers on their own.

/// `https://<domain>/<page>#<mark>.<challenge>.<back>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteAsk {
    /// Which home asks.
    pub mark: String,
    /// Of the secret or the question the home keeps.
    pub challenge: String,
    /// Where the site sends the browser back: a host and a port.
    pub back: String,
}

impl SiteAsk {
    #[must_use]
    pub fn fragment(&self) -> String {
        format!("{}.{}.{}", self.mark, self.challenge, self.back)
    }

    /// Reads one as the site does. Where `back` may lead is for who reads to say.
    #[must_use]
    pub fn read(fragment: &str) -> Option<Self> {
        let mut parts = fragment.splitn(3, '.');
        let mut part = || parts.next().filter(|part| !part.is_empty());
        Some(Self {
            mark: part()?.to_owned(),
            challenge: part()?.to_owned(),
            back: part()?.to_owned(),
        })
    }
}

/// Whether `back` is a port of the computer of whoever opens it, and so never an address of
/// somebody else.
#[must_use]
pub fn is_this_computer(back: &str) -> bool {
    let port = back
        .strip_prefix("localhost:")
        .or_else(|| back.strip_prefix("127.0.0.1:"));
    port.is_some_and(|port| {
        port.bytes().all(|byte| byte.is_ascii_digit())
            && port.parse::<u16>().is_ok_and(|port| port != 0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_asked_is_read_as_it_was_written() {
        let asked = SiteAsk {
            mark: "Zmh6rfhivXdsj8GL".to_owned(),
            challenge: "abc".to_owned(),
            back: "127.0.0.1:4317".to_owned(),
        };

        assert_eq!(SiteAsk::read(&asked.fragment()), Some(asked));
        for short in ["", "mark", "mark.challenge", "mark..localhost:1", ".a.b"] {
            assert_eq!(SiteAsk::read(short), None, "{short}");
        }
    }

    #[test]
    fn only_a_port_of_this_computer_is_sent_back_to() {
        for here in ["localhost:4317", "127.0.0.1:1", "127.0.0.1:65535"] {
            assert!(is_this_computer(here), "{here}");
        }
        for elsewhere in [
            "localhost",
            "localhost:0",
            "localhost:+80",
            "localhost:65536",
            "localhost:80/x",
            "localhost:80@evil.example",
            "localhost.evil.example:80",
            "127.0.0.1.evil.example:80",
            "evil.example:80",
            "192.168.0.10:4317",
            "",
        ] {
            assert!(!is_this_computer(elsewhere), "{elsewhere}");
        }
    }
}
