//! What the two sides say of the line itself, in JSON.

use std::{
    fmt,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    ops::Not,
};

use serde::{Deserialize, Serialize};

use crate::PORTS;

/// How long the value of a `dns-01` challenge is written.
const CHALLENGE_VALUE: usize = 43;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Message {
    /// From the home, first: who it is, proved by signing what only this TLS session has.
    Hello {
        version: u32,
        key: String,
        proof: String,
    },
    /// From a home of no account: what puts it in one.
    Join(Join),
    /// Where the home can be reached without the bridge, when it can.
    Reach {
        #[serde(skip_serializing_if = "Option::is_none")]
        house: Option<Ipv4Addr>,
        /// Where the home answers with the certificate of its name, on either address.
        #[serde(skip_serializing_if = "Option::is_none")]
        house_port: Option<u16>,
        #[serde(skip_serializing_if = "Option::is_none")]
        internet: Option<Ipv6Addr>,
        /// The other homes of the account may go out by the internet of this one.
        #[serde(default, skip_serializing_if = "Not::not")]
        lends: bool,
        /// The version of the program, told to a service that lists the servers of an account.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        program: Option<String>,
    },
    /// The account at the certificate authority the home asks its certificates with.
    Issuer { account: String, proof: String },
    /// From the home: put this value at `_acme-challenge.<name>`, as `proof` says it asked.
    Certify { value: String, proof: String },
    /// From the bridge: every name server of the domain gives it.
    Certifying { value: String },
    /// From the home: the authority looked, however it went.
    Certified {},
    /// From the home: take me out of the account.
    Leave {},
    /// From the bridge: the home is of an account, and answers to `name`.
    Welcome {
        name: String,
        /// What the person calls this computer on the site.
        label: String,
        /// Where the bridge takes the visitors of the name.
        #[serde(default = "first_port")]
        port: u16,
        /// Checks the tickets of the visitors.
        ticket_key: String,
        /// The time there, in seconds since 1970.
        time: i64,
        /// The e-mail of the account with its middle left out, to be shown.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        account: Option<String>,
        /// The homes of the account, signed by the service: see [`Homes`](crate::Homes). Left out
        /// by a service that does not know of homes that lend their internet.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        homes: Option<String>,
        /// The address the bridge sees this home come from, which it therefore never opens for
        /// another.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<IpAddr>,
        /// The service answers `servers`, `introduce` and `invite`. A home sends none of them to
        /// one that does not say so, which would close the line on them.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        servers: bool,
    },
    /// From the home: which other computers are of its account.
    Servers {},
    /// From the bridge, in answer.
    ServersAre { list: Vec<Peer> },
    /// From the home: a pass to come to the computer of this name, of the same account.
    Introduce { to: String },
    /// From the bridge, in answer. No pass when that name is not of this account.
    Introduced {
        to: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pass: Option<String>,
    },
    /// From the home: a word that puts one new computer in this account.
    Invite {},
    /// From the bridge, in answer: good once, for `seconds`.
    Invited { word: String, seconds: u32 },
    /// From the bridge: the home is of no account.
    Unlinked { time: i64 },
    /// From the bridge, which then closes.
    Refused { reason: Refusal },
    /// From either: nothing new is opened, and the line closes once what is open ends.
    Bye {},
}

fn first_port() -> u16 {
    PORTS[0]
}

/// Another computer of the same account, as the service knows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Peer {
    pub name: String,
    /// What the person calls it.
    pub label: String,
    #[serde(default = "first_port")]
    pub port: u16,
    pub online: bool,
    /// When it was last heard of, in seconds since 1970.
    pub seen_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,
}

/// What a home of no account is put in one with.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Join {
    /// What the site gave the browser of this computer, and the secret the home made for it.
    Grant { grant: String, secret: String },
    /// The code a terminal shows, which the person compares on the site.
    Code { code: String },
    /// The word a computer already of the account was given for a new one.
    Invite { invite: String },
}

/// Neither a grant, a secret, a code nor a word is ever written to a log.
impl fmt::Debug for Join {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Grant { .. } => "Grant",
            Self::Code { .. } => "Code",
            Self::Invite { .. } => "Invite",
        })
    }
}

/// Whether `value` is written as the digest of a `dns-01` challenge, which is all that may go in
/// the record of a name.
#[must_use]
pub fn is_challenge_value(value: &str) -> bool {
    value.len() == CHALLENGE_VALUE
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Refusal {
    /// The bridge speaks another protocol.
    Version,
    /// The proof of who the home is does not hold.
    Proof,
    /// What a joining was asked with is not good, or not confirmed in time.
    Expired,
    /// Too many of this home, or of this account.
    Busy,
    /// This home does not lend its internet to who asks.
    Off,
    /// What this home lends a month is used up.
    Over,
}
