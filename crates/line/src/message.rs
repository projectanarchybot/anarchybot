//! What the two sides say of the line itself, in JSON.

use std::net::{Ipv4Addr, Ipv6Addr};

use serde::{Deserialize, Serialize};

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
    /// From a home of no account: `code` is what the person compares on the site.
    Join { code: String },
    /// Where the home can be reached without the bridge, when it can.
    Reach {
        #[serde(skip_serializing_if = "Option::is_none")]
        house: Option<Ipv4Addr>,
        #[serde(skip_serializing_if = "Option::is_none")]
        internet: Option<Ipv6Addr>,
    },
    /// The account at the certificate authority the home asks its certificates with.
    Issuer { account: String, proof: String },
    /// From the home: take me out of the account.
    Leave {},
    /// From the bridge: the home is of an account, and answers to `name`.
    Welcome {
        name: String,
        /// What the person calls this computer on the site.
        label: String,
        /// Checks the tickets of the visitors.
        ticket_key: String,
        /// The time there, in seconds since 1970.
        time: i64,
    },
    /// From the bridge: the home is of no account.
    Unlinked { time: i64 },
    /// From the bridge, which then closes.
    Refused { reason: Refusal },
    /// From either: nothing new is opened, and the line closes once what is open ends.
    Bye {},
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Refusal {
    /// The bridge speaks another protocol.
    Version,
    /// The proof of who the home is does not hold.
    Proof,
    /// The code of joining was not confirmed in time.
    Expired,
    /// Too many of this home, or of this account.
    Busy,
}
