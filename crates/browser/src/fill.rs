//! What the server itself writes into a page: a name and a password, a new password, a card or
//! the details of a person. None of it passes through a tool that a model calls.

use anarchy_engine::{Bill, Deed};
use anarchy_tools::Address;
use serde_json::{Value, json};

use crate::{
    BrowserError,
    bill::bill as bill_of,
    money::amount_of,
    page::Page,
    pool::Browsers,
    window::{Shown, Window},
};

pub(crate) const SCRIPT: &str = include_str!("fill.js");
/// The world the script runs in, apart from the scripts of the page.
pub(crate) const WORLD: &str = "anarchy-fill";

/// The site of an address, as passwords are kept for it: scheme, host without `www.` and port.
/// `None` for what is no web address, and for one where a password may not be written: without
/// encryption, unless it is this machine.
#[must_use]
pub fn site_of_address(text: &str) -> Option<String> {
    let text = text.trim();
    let whole = if text.contains("://") {
        text.to_owned()
    } else {
        format!("https://{text}")
    };
    let after = whole.find("://")? + 3;
    let end = whole[after..]
        .find(['/', '?', '#'])
        .map_or(whole.len(), |found| after + found);
    // Without a scheme an address is a host and maybe a port, and `javascript:` is neither.
    let port_is_number = whole[after..end].rsplit_once(':').is_none_or(|(_, port)| {
        port.ends_with(']') || (!port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()))
    });
    if !port_is_number {
        return None;
    }
    let address = Address::parse(&whole[..end]).ok()?;
    if !address.is_private() || !address.host().is_ascii() {
        return None;
    }
    let host = address.host().to_ascii_lowercase();
    let host = host.trim_end_matches('.');
    let host = host.strip_prefix("www.").unwrap_or(host);
    if host.is_empty() {
        return None;
    }
    let (scheme, usual) = if address.is_encrypted() {
        ("https", 443)
    } else {
        ("http", 80)
    };
    Some(match address.port().filter(|port| *port != usual) {
        Some(port) => format!("{scheme}://{host}:{port}"),
        None => format!("{scheme}://{host}"),
    })
}

/// What is looked for in a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want {
    SignIn,
    NewPassword,
    Card,
    /// The details named, of those the person gave.
    Details,
    /// The field of a code of entry, or its boxes.
    Code,
}

impl Want {
    fn name(self) -> &'static str {
        match self {
            Self::SignIn => "signIn",
            Self::NewPassword => "newPassword",
            Self::Card => "card",
            Self::Details => "details",
            Self::Code => "code",
        }
    }
}

/// The plain details of a person. An empty one is not filled.
#[derive(Debug, Clone, Copy, Default)]
pub struct Details<'a> {
    pub name: &'a str,
    pub phone: &'a str,
    pub email: &'a str,
    pub street: &'a str,
    pub city: &'a str,
    pub region: &'a str,
    pub postcode: &'a str,
}

/// What is to be written.
#[derive(Clone, Copy)]
pub enum Fill<'a> {
    /// Into the way in, which is then sent. A way in that asks for the name first gets only it.
    /// The code is written when the same form asks for it too.
    SignIn {
        user: &'a str,
        password: &'a str,
        code: Option<&'a str>,
    },
    /// The code of entry, which is then sent.
    Code { code: &'a str },
    /// Into the fields of a new password. Nothing is sent. An empty name is not written.
    NewPassword { user: &'a str, password: &'a str },
    /// The card and the code on its back, then sent: only while the page asks for this amount,
    /// or, when none was read, while none can still be read.
    Card {
        /// Digits only.
        number: &'a str,
        holder: &'a str,
        /// As MM/YY.
        expiry: &'a str,
        code: &'a str,
        amount: Option<&'a str>,
        /// With no yes of the person: written only while the page leaves no doubt of this.
        alone: Option<&'a Bill>,
    },
    /// Nothing is sent.
    Details(Details<'a>),
}

impl Fill<'_> {
    fn want(self) -> Want {
        match self {
            Self::SignIn { .. } => Want::SignIn,
            Self::NewPassword { .. } => Want::NewPassword,
            Self::Card { .. } => Want::Card,
            Self::Details(_) => Want::Details,
            Self::Code { .. } => Want::Code,
        }
    }

    /// What each field may be given, the first that fits it.
    fn values(self) -> Vec<(&'static str, Vec<String>)> {
        let one = |role, value: &str| (role, vec![value.to_owned()]);
        let found = match self {
            Self::SignIn {
                user,
                password,
                code,
            } => vec![
                one("user", user),
                one("password", password),
                one("code", code.unwrap_or_default()),
            ],
            Self::Code { code } => vec![one("code", code)],
            Self::NewPassword { user, password } => {
                vec![one("user", user), one("password", password)]
            }
            Self::Card {
                number,
                holder,
                expiry,
                code,
                ..
            } => {
                let (month, year) = expiry.split_once('/').unwrap_or((expiry, ""));
                let short_month = month.trim_start_matches('0');
                let dates = [
                    format!("{month}/{year}"),
                    format!("{month}{year}"),
                    format!("{month}/20{year}"),
                ];
                let dates = if dates[0].len() > 5 {
                    dates.to_vec()
                } else {
                    vec![dates[0].clone(), dates[1].clone()]
                };
                vec![
                    one("number", number),
                    one("holder", holder),
                    ("month", vec![month.to_owned(), short_month.to_owned()]),
                    ("year", vec![format!("20{year}"), year.to_owned()]),
                    ("expiry", dates),
                    one("code", code),
                ]
            }
            Self::Details(details) => {
                let (given, family) = details.name.split_once(' ').unwrap_or((details.name, ""));
                [
                    ("name", details.name),
                    ("given", given),
                    ("family", family),
                    ("email", details.email),
                    ("tel", details.phone),
                    ("street", details.street),
                    ("city", details.city),
                    ("region", details.region),
                    ("postcode", details.postcode),
                ]
                .into_iter()
                .map(|(role, value)| one(role, value))
                .collect()
            }
        };
        found
            .into_iter()
            .filter(|(_, values)| values.iter().any(|value| !value.is_empty()))
            .collect()
    }
}

/// What a page asks for, as it is now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Survey {
    /// What the field of the name holds, empty when there is none.
    pub user: String,
    /// The sum the payment form asks for, when it names exactly one.
    pub amount: Option<String>,
    /// What the payment form would pay, when it leaves no doubt.
    pub bill: Option<Bill>,
    /// Whether there is a field of a password.
    pub password: bool,
    /// How many fields take a code of entry: more than one when it goes a digit to each.
    pub code: usize,
    /// The field of the password is as one that was not taken: emptied, marked or with the page
    /// saying so.
    pub wrong: bool,
}

/// What came of filling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filled {
    /// Whether the form was sent too.
    pub sent: bool,
    /// The page as it is after, as a tool reads it.
    pub page: String,
}

/// Why nothing was written.
#[derive(Debug, thiserror::Error)]
pub enum Unfilled {
    #[error("there is no page open")]
    NoPage,
    #[error("the person has the browser")]
    Held,
    #[error("the page is not of the site it was kept for")]
    OtherSite,
    #[error("there is no field for it on the page")]
    NoFields,
    #[error("the page asks for a new password")]
    AsksNew,
    #[error("the fields changed or are hidden")]
    Moved,
    #[error("the amount on the page is not the one that was allowed")]
    Amount,
    #[error("the form would send it without encryption")]
    Insecure,
    #[error(transparent)]
    Browser(#[from] BrowserError),
}

/// The fields found, by their objects in the page.
struct Found {
    world: Value,
    roles: Vec<String>,
    user: String,
    texts: Vec<String>,
    bill: Option<Bill>,
    fields: Vec<String>,
    wrong: bool,
}

impl Browsers {
    /// The site of the page the agent has open in a conversation, when something may be written
    /// there.
    pub async fn site_shown(&self, conversation: &str, agent: &str) -> Option<String> {
        let shown = self.bots_window(conversation, agent).shown_of(agent)?;
        let place = shown.page.place().await.ok()?;
        site_of_address(&place.url)
    }

    /// The page the agent has open, as a tool reads it.
    ///
    /// # Errors
    ///
    /// Fails when there is no page, or the person has the browser.
    pub async fn reading(&self, conversation: &str, agent: &str) -> Result<String, Unfilled> {
        let (_, shown) = self.ready(conversation, agent)?;
        let _busy = shown.running.busy();
        Ok(crate::act::reading(&shown.page).await?)
    }

    /// What the page asks for, without writing anything.
    ///
    /// # Errors
    ///
    /// Fails when there is no page of this site with such a form.
    pub async fn survey(
        &self,
        conversation: &str,
        agent: &str,
        site: &str,
        want: Want,
    ) -> Result<Survey, Unfilled> {
        let (_, shown) = self.ready(conversation, agent)?;
        let _busy = shown.running.busy();
        let found = locate(&shown.page, site, want, &[]).await?;
        Ok(Survey {
            user: found.user,
            amount: amount_of(&found.texts),
            bill: found.bill,
            password: found.roles.iter().any(|role| role == "password"),
            code: found.roles.iter().filter(|role| *role == "code").count(),
            wrong: found.wrong,
        })
    }

    /// Writes into the page the agent shows, which is checked at this moment to be of `site`.
    ///
    /// # Errors
    ///
    /// Fails when nothing was written.
    pub async fn fill(
        &self,
        conversation: &str,
        agent: &str,
        site: &str,
        fill: Fill<'_>,
    ) -> Result<Filled, Unfilled> {
        let (window, shown) = self.ready(conversation, agent)?;
        let _busy = shown.running.busy();
        window.begin(Deed::Type, crate::act::shown(site));
        let written = write(&shown.page, site, fill).await;
        window.end(written.is_ok(), None);
        written
    }

    pub(crate) fn ready(
        &self,
        conversation: &str,
        agent: &str,
    ) -> Result<(std::sync::Arc<Window>, Shown), Unfilled> {
        let window = self.bots_window(conversation, agent);
        if *window.held.borrow() {
            return Err(Unfilled::Held);
        }
        let shown = window.shown_of(agent).ok_or(Unfilled::NoPage)?;
        Ok((window, shown))
    }
}

async fn write(page: &Page, site: &str, fill: Fill<'_>) -> Result<Filled, Unfilled> {
    let values = fill.values();
    let details: Vec<_> = values.iter().map(|(role, _)| *role).collect();
    let found = locate(page, site, fill.want(), &details).await?;
    match fill {
        Fill::Card { amount, alone, .. }
            if amount_of(&found.texts).as_deref() != amount
                || alone.is_some_and(|bill| found.bill.as_ref() != Some(bill)) =>
        {
            return Err(Unfilled::Amount);
        }
        Fill::NewPassword { .. } if !found.roles.iter().any(|role| role == "password") => {
            return Err(Unfilled::NoFields);
        }
        // A page that asks only for a code is not a way in: it would be sent empty.
        Fill::SignIn { .. } if found.roles.iter().all(|role| role == "code") => {
            return Err(Unfilled::NoFields);
        }
        _ => {}
    }
    // Hidden from every reading before anything is written, also if the writing stops halfway.
    for (role, field) in found.roles.iter().zip(&found.fields) {
        // A name the page already had is left there: nothing of the person is written over it.
        let left =
            matches!(fill, Fill::NewPassword { .. }) && role == "user" && !found.user.is_empty();
        if left || matches!(fill, Fill::Details(_)) {
            continue;
        }
        let described = page
            .call("DOM.describeNode", json!({"objectId": field}))
            .await?;
        if let Some(backend) = described["node"]["backendNodeId"].as_i64() {
            page.keep_secret(backend);
        }
    }
    match fill {
        Fill::SignIn { password, code, .. } => {
            page.hush(password);
            if let Some(code) = code.filter(|_| found.roles.iter().any(|role| role == "code")) {
                page.hush(code);
            }
        }
        Fill::NewPassword { password, .. } => page.hush(password),
        Fill::Code { code } => page.hush(code),
        Fill::Card { number, code, .. } => {
            page.hush(number);
            page.hush(&grouped(number));
            page.hush_here(code);
        }
        Fill::Details(_) => {}
    }
    let spec = json!({
        "site": site,
        "want": fill.want().name(),
        "roles": found.roles,
        "values": values.into_iter().collect::<std::collections::HashMap<_, _>>(),
        "texts": found.texts,
        "alone": matches!(fill, Fill::Card { alone: Some(_), .. }),
        "submit": matches!(fill, Fill::SignIn { .. } | Fill::Card { .. } | Fill::Code { .. }),
    });
    let mut arguments = vec![json!({"value": spec})];
    arguments.extend(found.fields.iter().map(|field| json!({"objectId": field})));
    let answered = page
        .call(
            "Runtime.callFunctionOn",
            json!({
                "executionContextId": found.world, "functionDeclaration": SCRIPT,
                "arguments": arguments, "returnByValue": true,
            }),
        )
        .await?;
    let sent = match answered["result"]["value"]["status"].as_str() {
        Some("sent") => true,
        Some("filled") => false,
        Some("otherSite") => return Err(Unfilled::OtherSite),
        Some("amount") => return Err(Unfilled::Amount),
        Some("insecure") => return Err(Unfilled::Insecure),
        _ => return Err(Unfilled::Moved),
    };
    page.settle().await;
    Ok(Filled {
        sent,
        page: crate::act::reading(page).await?,
    })
}

async fn locate(page: &Page, site: &str, want: Want, roles: &[&str]) -> Result<Found, Unfilled> {
    let world = page.world(WORLD).await?;
    let spec = json!({"site": site, "want": want.name(), "roles": roles});
    let answered = page
        .call(
            "Runtime.callFunctionOn",
            json!({
                "executionContextId": world, "functionDeclaration": SCRIPT,
                "arguments": [{"value": spec}],
            }),
        )
        .await?;
    let Some(array) = answered["result"]["objectId"].as_str() else {
        return Err(Unfilled::NoFields);
    };
    let held = page
        .call(
            "Runtime.getProperties",
            json!({"objectId": array, "ownProperties": true}),
        )
        .await?;
    let mut entries: Vec<_> = held["result"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| Some((one["name"].as_str()?.parse::<usize>().ok()?, &one["value"])))
        .collect();
    entries.sort_unstable_by_key(|(at, _)| *at);
    let mut entries = entries.into_iter().map(|(_, value)| value);
    let status: Value = entries
        .next()
        .and_then(|first| serde_json::from_str(first["value"].as_str()?).ok())
        .unwrap_or_default();
    match status["status"].as_str() {
        Some("found") => {}
        Some("otherSite") => return Err(Unfilled::OtherSite),
        Some("newPassword") => return Err(Unfilled::AsksNew),
        _ => return Err(Unfilled::NoFields),
    }
    let texts = |key: &str| {
        status[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| one.as_str().map(str::to_owned))
            .collect::<Vec<_>>()
    };
    let amounts = texts("texts");
    let said = |key: &str| status[key].as_str();
    // Only the form of a card says these, and all a form says when it is not too much to read.
    let bill = said("said").and_then(|form| {
        let button = said("button").unwrap_or_default();
        bill_of(site, button, &amounts, &texts("money"), form)
    });
    Ok(Found {
        world,
        roles: texts("roles"),
        user: status["user"].as_str().unwrap_or_default().to_owned(),
        texts: amounts,
        bill,
        wrong: status["wrong"].as_bool().unwrap_or_default(),
        fields: entries
            .filter_map(|one| one["objectId"].as_str().map(str::to_owned))
            .collect(),
    })
}

/// A number of a card as pages often show it, in groups of four.
fn grouped(number: &str) -> String {
    let digits: Vec<_> = number.chars().collect();
    digits
        .chunks(4)
        .map(|group| group.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_site_is_its_scheme_host_and_port() {
        for (given, site) in [
            ("Loja.example/entrar?x=1", "https://loja.example"),
            ("https://www.loja.example:443/", "https://loja.example"),
            ("https://loja.example.:8443", "https://loja.example:8443"),
            ("http://localhost:5173/a", "http://localhost:5173"),
            ("http://127.0.0.1", "http://127.0.0.1"),
        ] {
            assert_eq!(site_of_address(given).as_deref(), Some(site), "{given}");
        }
        for refused in [
            "http://loja.example",
            "https://ana:x@loja.example",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "https://lója.example",
            "",
        ] {
            assert_eq!(site_of_address(refused), None, "{refused}");
        }
    }
}
