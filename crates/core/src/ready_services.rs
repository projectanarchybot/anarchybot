//! Services that are read by their key, offered ready to whoever adds one: where each is, how
//! its key goes and what may be read, as its public documentation says. What the person adds by
//! hand works the same way.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ReadyService {
    pub key: &'static str,
    pub name: &'static str,
    pub address: &'static str,
    /// The header its key goes in. Without one, `Authorization: Bearer`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header: Option<&'static str>,
    /// The page of the service where keys are made, as its documentation gives it.
    #[serde(rename = "keysAt", skip_serializing_if = "Option::is_none")]
    pub keys_at: Option<&'static str>,
    pub reads: &'static [ReadyRead],
}

/// The fields of one read of [`anarchy_tools::KeyedRead`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ReadyRead {
    pub name: &'static str,
    pub path: &'static str,
    pub brings: &'static str,
}

const fn read(name: &'static str, path: &'static str, brings: &'static str) -> ReadyRead {
    ReadyRead { name, path, brings }
}

pub const READY_SERVICES: [ReadyService; 4] = [
    ReadyService {
        key: "hostinger",
        name: "Hostinger",
        address: "https://developers.hostinger.com",
        header: None,
        keys_at: Some("https://hpanel.hostinger.com/profile/api"),
        reads: &[
            read(
                "subscriptions",
                "/api/billing/v1/subscriptions",
                "Subscriptions: status, what renewing costs in cents, when each is next charged \
                 and when it ends.",
            ),
            read(
                "domains",
                "/api/domains/v1/portfolio",
                "Domains: status and when each ends.",
            ),
            read(
                "payment_methods",
                "/api/billing/v1/payment-methods",
                "Ways of paying: which are expired and when each expires.",
            ),
            read(
                "servers",
                "/api/vps/v1/virtual-machines",
                "Virtual servers and the state of each.",
            ),
        ],
    },
    ReadyService {
        key: "cloudflare",
        name: "Cloudflare",
        address: "https://api.cloudflare.com/client/v4",
        header: None,
        keys_at: Some("https://dash.cloudflare.com/?to=/:account/settings/profile/api-tokens"),
        reads: &[
            read("accounts", "/accounts", "Accounts, with their ids."),
            read("sites", "/zones", "Sites and the state of each."),
            read(
                "domains",
                "/accounts/{account_id}/registrar/registrations",
                "Domains registered in an account: when each ends and whether it renews by itself.",
            ),
            read(
                "subscriptions",
                "/user/subscriptions",
                "Subscriptions: price and when the period of each ends.",
            ),
        ],
    },
    ReadyService {
        key: "digitalocean",
        name: "DigitalOcean",
        address: "https://api.digitalocean.com",
        header: None,
        keys_at: None,
        reads: &[
            read(
                "balance",
                "/v2/customers/my/balance",
                "What is owed and what was used this month.",
            ),
            read(
                "invoices",
                "/v2/customers/my/invoices",
                "Invoices and the one of this month so far.",
            ),
            read("servers", "/v2/droplets", "Servers and the state of each."),
        ],
    },
    ReadyService {
        key: "asaas",
        name: "Asaas",
        address: "https://api.asaas.com",
        header: Some("access_token"),
        keys_at: Some("https://www.asaas.com/customerApiAccessToken/index"),
        reads: &[
            read("balance", "/v3/finance/balance", "Money in the account."),
            read(
                "to_receive",
                "/v3/payments?status=PENDING&limit=100",
                "Charges not yet paid to you, with value and day due.",
            ),
            read(
                "overdue",
                "/v3/payments?status=OVERDUE&limit=100",
                "Charges that are late, with value and day due.",
            ),
            read(
                "due_until",
                "/v3/payments?status=PENDING&limit=100&dueDate[le]={until}",
                "Charges not yet paid that are due up to a day, written 2026-01-31.",
            ),
        ],
    },
];

#[cfg(test)]
mod tests {
    use anarchy_tools::{Address, ByKey, KeyedRead};

    use super::*;

    #[test]
    fn every_ready_one_can_be_added() {
        for service in READY_SERVICES {
            let reads = service.reads.iter().map(|one| KeyedRead {
                name: one.name.to_owned(),
                path: one.path.to_owned(),
                brings: one.brings.to_owned(),
            });
            let by_key = ByKey {
                header: service.header.map(str::to_owned),
                reads: reads.collect(),
            };
            assert_eq!(by_key.check(), Ok(()), "{}", service.key);
            let address = Address::parse(service.address);
            assert!(
                address.is_ok_and(|at| at.is_encrypted() && at.is_of_the_web()),
                "{}",
                service.key
            );
            assert!(
                service.keys_at.is_none_or(|at| at.starts_with("https://")),
                "{}",
                service.key
            );
        }
    }
}
