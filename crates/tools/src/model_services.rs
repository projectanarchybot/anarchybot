//! The services of models the program knows by itself: what each one has, what it costs, how
//! much is left in the account and, for OpenRouter, how a key is given for a yes on its page.
//!
//! OpenRouter: <https://openrouter.ai/docs/guides/overview/auth/oauth>,
//! <https://openrouter.ai/docs/api/api-reference/models/get-models>,
//! <https://openrouter.ai/docs/api/api-reference/api-keys/get-current-key>.
//! DeepSeek: <https://api-docs.deepseek.com/api/list-models>,
//! <https://api-docs.deepseek.com/api/get-user-balance>,
//! <https://api-docs.deepseek.com/quick_start/pricing>.
//! MiniMax, which says no balance to the key that runs its models:
//! <https://platform.minimax.io/docs/api-reference/models/openai/list-models>,
//! <https://platform.minimax.io/docs/guides/text-models-matrix>,
//! <https://platform.minimax.io/docs/pricing/overview>.

use hyper::{Method, body::Bytes};
use serde::{Deserialize, de::DeserializeOwned};

use crate::{
    Address, Http, ServiceProblem,
    oauth::form,
    service::{ask, problem, usable_model},
};

/// A list longer than this is cut.
const MOST_MODELS: usize = 2000;
/// A price for one token is given for this many.
const MILLION: f64 = 1_000_000.0;
/// The efforts the tool that runs these models takes.
const EFFORTS: [&str; 6] = ["minimal", "low", "medium", "high", "xhigh", "max"];

/// One model of a service. Prices are in dollars for a million tokens, when the service says.
#[derive(Debug, Clone, PartialEq)]
pub struct CatalogueModel {
    pub id: String,
    pub name: String,
    pub input: Option<f64>,
    /// Of what was sent before and the service still keeps.
    pub cached: Option<f64>,
    pub output: Option<f64>,
    pub images: bool,
    pub efforts: Vec<String>,
    pub default_effort: Option<String>,
}

impl CatalogueModel {
    #[must_use]
    pub fn is_free(&self) -> bool {
        self.input == Some(0.0) && self.output == Some(0.0)
    }
}

/// What is left to spend in an account.
#[derive(Debug, Clone, PartialEq)]
pub struct Balance {
    pub amount: f64,
    /// As the service writes it, like `USD`.
    pub currency: String,
}

/// The models of OpenRouter that can call tools, without which a bot cannot work.
///
/// # Errors
///
/// Fails when the list cannot be had.
pub async fn openrouter_models(
    http: &Http,
    api: &Address,
    key: &str,
) -> Result<Vec<CatalogueModel>, ServiceProblem> {
    let listed = get::<Listed<OpenRouterModel>>(http, api, "models", key).await?;
    Ok(listed
        .data
        .into_iter()
        .filter(|model| model.supported_parameters.iter().any(|one| one == "tools"))
        .filter(|model| usable_model(&model.id))
        .take(MOST_MODELS)
        .map(OpenRouterModel::read)
        .collect())
}

/// The models of DeepSeek, with the prices of its page: its list gives none.
///
/// # Errors
///
/// Fails when the list cannot be had.
pub async fn deepseek_models(
    http: &Http,
    api: &Address,
    key: &str,
) -> Result<Vec<CatalogueModel>, ServiceProblem> {
    plain_models(http, api, key, &DEEPSEEK_PRICES).await
}

/// The models of MiniMax, whose list gives only their names. It is also how a key is tried.
/// `in_dollars` is false for an account of China, which pays other prices in another money.
///
/// # Errors
///
/// Fails when the key is not taken or the service does not answer.
pub async fn minimax_models(
    http: &Http,
    api: &Address,
    key: &str,
    in_dollars: bool,
) -> Result<Vec<CatalogueModel>, ServiceProblem> {
    let prices: &[_] = if in_dollars { &MINIMAX_PRICES } else { &[] };
    let mut models = plain_models(http, api, key, prices).await?;
    for model in &mut models {
        // Every one on its page of today sees images.
        model.images = true;
        if MINIMAX_THINKING.contains(&model.id.as_str()) {
            let efforts = EFFORTS.iter().filter(|&&one| one != "minimal");
            model.efforts = efforts.map(|&one| one.to_owned()).collect();
            model.default_effort = Some("max".to_owned());
        }
    }
    Ok(models)
}

/// A list in the plain format, with the prices known from the page of the service.
async fn plain_models(
    http: &Http,
    api: &Address,
    key: &str,
    prices: &[(&str, [f64; 3])],
) -> Result<Vec<CatalogueModel>, ServiceProblem> {
    let listed = get::<Listed<PlainModel>>(http, api, "models", key).await?;
    Ok(listed
        .data
        .into_iter()
        .filter(|model| usable_model(&model.id))
        .take(MOST_MODELS)
        .map(|model| model.read(prices))
        .collect())
}

/// What is left in an OpenRouter account, when it says. It is also how a key is tried.
///
/// # Errors
///
/// Fails when the key is not taken or the service does not answer.
pub async fn openrouter_balance(
    http: &Http,
    api: &Address,
    key: &str,
) -> Result<Option<Balance>, ServiceProblem> {
    #[derive(Deserialize)]
    struct Key {
        limit_remaining: Option<f64>,
    }
    #[derive(Deserialize)]
    struct Credits {
        total_credits: f64,
        total_usage: f64,
    }
    let of_key = get::<Data<Key>>(http, api, "key", key).await?.data;
    let amount = match of_key.limit_remaining {
        Some(left) => Some(left),
        // Some keys may not ask for the credits of the account: then there is nothing to show.
        None => get::<Data<Credits>>(http, api, "credits", key)
            .await
            .ok()
            .map(|said| said.data.total_credits - said.data.total_usage),
    };
    Ok(amount.map(|amount| Balance {
        amount,
        currency: "USD".to_owned(),
    }))
}

/// What is left in a DeepSeek account. It is also how a key is tried.
///
/// # Errors
///
/// Fails when the key is not taken or the service does not answer.
pub async fn deepseek_balance(
    http: &Http,
    api: &Address,
    key: &str,
) -> Result<Option<Balance>, ServiceProblem> {
    #[derive(Deserialize)]
    struct Said {
        balance_infos: Vec<Info>,
    }
    #[derive(Deserialize)]
    struct Info {
        currency: String,
        total_balance: String,
    }
    let said = get::<Said>(http, api, "user/balance", key).await?;
    // One balance for each currency paid in: the first with something in it.
    let mut balances = said.balance_infos.into_iter().filter_map(|info| {
        Some(Balance {
            amount: info.total_balance.parse().ok()?,
            currency: info.currency,
        })
    });
    let first = balances.next();
    Ok(balances
        .find(|one| one.amount > 0.0 && first.as_ref().is_some_and(|first| first.amount <= 0.0))
        .or(first))
}

/// The page of OpenRouter where the person says yes. It sends the browser back to `back` with a
/// code, which only whoever holds the verifier of `challenge` can exchange.
#[must_use]
pub fn openrouter_page(page: &str, back: &str, challenge: &str) -> String {
    let query = form(&[
        ("callback_url", back),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
        ("key_label", "anarchy"),
    ]);
    format!("{page}?{query}")
}

/// Exchanges the code of the page for a key.
///
/// # Errors
///
/// Fails when the code is not taken or the service does not answer.
pub async fn openrouter_key(
    http: &Http,
    api: &Address,
    code: &str,
    verifier: &str,
) -> Result<String, ServiceProblem> {
    #[derive(Deserialize)]
    struct Said {
        key: String,
    }
    let uri = api.join("auth/keys").ok_or(ServiceProblem::Unreachable)?;
    let body = serde_json::json!({
        "code": code,
        "code_verifier": verifier,
        "code_challenge_method": "S256",
    });
    let body = Bytes::from(body.to_string());
    let (status, answer) = ask(http, Method::POST, uri, None, body).await?;
    if status.is_client_error() {
        return Err(ServiceProblem::Refused);
    }
    if !status.is_success() {
        return Err(problem(status));
    }
    let said: Said = serde_json::from_slice(&answer).map_err(|_| ServiceProblem::Failing)?;
    Ok(said.key)
}

async fn get<T: DeserializeOwned>(
    http: &Http,
    api: &Address,
    path: &str,
    key: &str,
) -> Result<T, ServiceProblem> {
    let uri = api.join(path).ok_or(ServiceProblem::Unreachable)?;
    let (status, body) = ask(http, Method::GET, uri, Some(key), Bytes::new()).await?;
    if !status.is_success() {
        return Err(problem(status));
    }
    serde_json::from_slice(&body).map_err(|_| ServiceProblem::Failing)
}

#[derive(Deserialize)]
struct Data<T> {
    data: T,
}

#[derive(Deserialize)]
struct Listed<T> {
    data: Vec<T>,
}

#[derive(Deserialize)]
struct OpenRouterModel {
    id: String,
    name: Option<String>,
    #[serde(default)]
    supported_parameters: Vec<String>,
    architecture: Option<Architecture>,
    pricing: Option<Pricing>,
    reasoning: Option<Reasoning>,
}

#[derive(Deserialize)]
struct Architecture {
    #[serde(default)]
    input_modalities: Vec<String>,
}

#[derive(Deserialize)]
struct Pricing {
    prompt: Option<String>,
    completion: Option<String>,
    input_cache_read: Option<String>,
}

#[derive(Deserialize)]
struct Reasoning {
    supported_efforts: Option<Vec<String>>,
    default_effort: Option<String>,
}

impl OpenRouterModel {
    fn read(self) -> CatalogueModel {
        // A negative price is said of what has none of its own, as the one that picks a model.
        let price = |text: Option<&String>| {
            let price: f64 = text?.parse().ok()?;
            (price >= 0.0).then_some(price * MILLION)
        };
        let pricing = self.pricing.as_ref();
        let (efforts, default_effort) = self.reasoning.map_or((None, None), |reasoning| {
            (reasoning.supported_efforts, reasoning.default_effort)
        });
        let (efforts, default_effort) = known(efforts.unwrap_or_default(), default_effort);
        CatalogueModel {
            name: self.name.unwrap_or_else(|| self.id.clone()),
            input: price(pricing.and_then(|one| one.prompt.as_ref())),
            cached: price(pricing.and_then(|one| one.input_cache_read.as_ref())),
            output: price(pricing.and_then(|one| one.completion.as_ref())),
            images: self
                .architecture
                .is_some_and(|one| one.input_modalities.iter().any(|kind| kind == "image")),
            efforts,
            default_effort,
            id: self.id,
        }
    }
}

#[derive(Deserialize)]
struct PlainModel {
    id: String,
    name: Option<String>,
    #[serde(default)]
    input_modalities: Vec<String>,
    effort: Option<PlainEffort>,
}

#[derive(Deserialize)]
struct PlainEffort {
    #[serde(default)]
    supported_levels: Vec<String>,
    default_level: Option<String>,
}

/// Dollars for a million tokens at the hours that cost most (the others cost half): sent, sent
/// before and kept, and answered. As on 1 January 2027,
/// <https://api-docs.deepseek.com/quick_start/pricing>.
const DEEPSEEK_PRICES: [(&str, [f64; 3]); 2] = [
    ("deepseek-flash", [0.30, 0.006, 1.20]),
    ("deepseek-v4-pro", [1.32, 0.044, 3.96]),
];

impl PlainModel {
    fn read(self, prices: &[(&str, [f64; 3])]) -> CatalogueModel {
        let price = prices
            .iter()
            .find(|(id, _)| *id == self.id)
            .map(|(_, price)| *price);
        let (efforts, default_effort) = self.effort.map_or((Vec::new(), None), |effort| {
            known(effort.supported_levels, effort.default_level)
        });
        CatalogueModel {
            name: self.name.unwrap_or_else(|| self.id.clone()),
            input: price.map(|[sent, _, _]| sent),
            cached: price.map(|[_, kept, _]| kept),
            output: price.map(|[_, _, answered]| answered),
            images: self.input_modalities.iter().any(|kind| kind == "image"),
            efforts,
            default_effort,
            id: self.id,
        }
    }
}

/// As above for MiniMax, as on 1 January 2027,
/// <https://platform.minimax.io/docs/pricing/overview>.
const MINIMAX_PRICES: [(&str, [f64; 3]); 4] = [
    ("MiniMax-M4", [0.80, 0.05, 3.10]),
    ("MiniMax-M4-Highspeed", [1.60, 0.10, 6.20]),
    ("MiniMax-M3.1-Flash", [0.15, 0.015, 0.60]),
    ("DeepSeek-Flash", [0.30, 0.006, 1.20]),
];

/// Those of MiniMax that think to a chosen depth; asking them not to think is an error.
const MINIMAX_THINKING: [&str; 3] = ["MiniMax-M4", "MiniMax-M4-Highspeed", "MiniMax-M3.1-Flash"];

/// Only the efforts that can be asked for, and a default only among them.
fn known(efforts: Vec<String>, default: Option<String>) -> (Vec<String>, Option<String>) {
    let efforts: Vec<String> = EFFORTS
        .iter()
        .filter(|known| efforts.iter().any(|one| one == *known))
        .map(|&one| one.to_owned())
        .collect();
    let default = default.filter(|default| efforts.contains(default));
    (efforts, default)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A price read for a token and not for a million would show everything as free.
    #[test]
    fn the_prices_of_openrouter_are_read_for_a_million() {
        let said = r#"{"id":"maker/one","name":"Maker: One","supported_parameters":["tools"],
            "architecture":{"input_modalities":["text","image"]},
            "pricing":{"prompt":"0.000003","completion":"0.000015","input_cache_read":"0.0000003"},
            "reasoning":{"supported_efforts":["high","low","odd"],"default_effort":"odd"}}"#;
        let model = serde_json::from_str::<OpenRouterModel>(said).map(OpenRouterModel::read);
        let model = model.ok();
        assert_eq!(
            model
                .as_ref()
                .map(|one| (one.input, one.output, one.images)),
            Some((Some(3.0), Some(15.0), true))
        );
        assert_eq!(
            model
                .as_ref()
                .map(|one| (&one.efforts[..], one.default_effort.clone())),
            Some((&["low".to_owned(), "high".to_owned()][..], None))
        );
        assert!(!model.is_some_and(|one| one.is_free()));
    }

    #[test]
    fn what_has_no_price_of_its_own_is_not_free() {
        let said = |price: &str| {
            let said =
                format!(r#"{{"id":"a","pricing":{{"prompt":"{price}","completion":"{price}"}}}}"#);
            let model = serde_json::from_str::<OpenRouterModel>(&said).map(OpenRouterModel::read);
            model.is_ok_and(|one| one.is_free())
        };
        assert!(said("0"));
        assert!(!said("-1"));
    }

    #[test]
    fn the_page_of_the_yes_says_where_to_come_back_and_proves_who_asked() {
        let page = openrouter_page(
            "https://openrouter.ai/auth",
            "https://casa.exemplo.com/oauth/openrouter?state=a",
            "abc",
        );
        assert_eq!(
            page,
            "https://openrouter.ai/auth?callback_url=https%3A%2F%2Fcasa.exemplo.com%2Foauth%2F\
             openrouter%3Fstate%3Da&code_challenge=abc&code_challenge_method=S256&key_label=anarchy"
        );
    }
}
