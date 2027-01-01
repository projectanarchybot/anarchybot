//! What the turns of an engine that reports no cost are worth, from their tokens, and what one is
//! about to cost, to say it before it is asked.
//!
//! Standard tier, short context, in US$ per million tokens, as read on 2026-12-22 from
//! <https://developers.openai.com/api/docs/pricing>. Codex does not say how long each request was
//! nor what it wrote to the cache, so neither the long context price nor the cache writes count.
//!
//! The ones of Claude, by the names its tool gives them, are those of 2026-12-24.

use anarchy_engine::TokenUsage;
use anarchy_tools::CatalogueModel;

struct Price {
    model: &'static str,
    input: f64,
    cached_input: f64,
    output: f64,
}

const fn price(model: &'static str, input: f64, cached_input: f64, output: f64) -> Price {
    Price {
        model,
        input,
        cached_input,
        output,
    }
}

/// The dearest one, which also prices a model that is not here: a limit must never fail open.
const DEAREST: Price = price("gpt-6-astra", 10.0, 1.0, 50.0);

/// The models Codex offers and the ones it has just stopped offering, and those of Claude, whose
/// tool says what a turn cost and is asked here only what one would.
static PRICES: [Price; 13] = [
    price("opus", 4.0, 0.2, 20.0),
    price("sonnet", 2.0, 0.1, 10.0),
    // What it reads from the cache is taken at the full price: never under what it costs.
    price("haiku", 0.1, 0.1, 0.5),
    price("gpt-6.3-astra", 8.0, 0.4, 40.0),
    price("gpt-6.2-astra", 8.0, 0.4, 40.0),
    price("gpt-6.2-sol", 2.0, 0.1, 10.0),
    price("gpt-6.1-sol", 2.0, 0.1, 10.0),
    price("gpt-6.1-terra", 1.0, 0.05, 5.0),
    price("gpt-6-sol", 2.0, 0.2, 10.0),
    price("gpt-6-luna", 0.1, 0.01, 0.5),
    price("gpt-5.6-sol", 5.0, 0.5, 30.0),
    price("gpt-5.6-terra", 2.0, 0.2, 12.0),
    price("gpt-5.6-luna", 0.2, 0.02, 1.2),
];

/// The model of `models` that costs least for a short request.
pub(crate) fn cheapest(models: &[String]) -> Option<&str> {
    let short = TokenUsage {
        input: 4_000,
        cached_input: 0,
        output: 500,
    };
    models
        .iter()
        .map(String::as_str)
        .min_by(|one, other| estimate(one, short).total_cmp(&estimate(other, short)))
}

pub(crate) fn estimate(model: &str, usage: TokenUsage) -> f64 {
    worth(found(model).unwrap_or(&DEAREST), usage)
}

/// [`estimate`] for a model whose price is known here, and `None` for another.
pub(crate) fn known(model: &str, usage: TokenUsage) -> Option<f64> {
    found(model).map(|price| worth(price, usage))
}

fn found(model: &str) -> Option<&'static Price> {
    PRICES.iter().find(|price| price.model == model)
}

/// What the tokens are worth at the price a service says of its model, when it says one.
pub(crate) fn listed(model: &CatalogueModel, usage: TokenUsage) -> Option<f64> {
    let (input, output) = (model.input?, model.output?);
    // One that says nothing of what it keeps charges it as sent.
    Some(dollars(usage, input, model.cached.unwrap_or(input), output))
}

fn worth(price: &Price, usage: TokenUsage) -> f64 {
    dollars(usage, price.input, price.cached_input, price.output)
}

/// For prices of a million tokens.
fn dollars(usage: TokenUsage, input: f64, cached: f64, output: f64) -> f64 {
    // Far below the numbers an f64 cannot hold exactly.
    let part = |tokens: u64, per_million: f64| tokens as f64 * per_million / 1e6;
    part(usage.input, input) + part(usage.cached_input, cached) + part(usage.output, output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_of_token_has_its_price_and_an_unknown_model_the_dearest() {
        let million = TokenUsage {
            input: 1_000_000,
            cached_input: 1_000_000,
            output: 1_000_000,
        };

        assert!((estimate("gpt-6.1-terra", million) - 6.05).abs() < 1e-9);
        assert!((estimate("something-new", million) - 61.0).abs() < 1e-9);
        assert_eq!(known("something-new", million), None);
        assert!(known("sonnet", million).is_some_and(|cost| (cost - 12.1).abs() < 1e-9));
        let dearest = PRICES.iter().all(|price| {
            price.input <= DEAREST.input
                && price.cached_input <= DEAREST.cached_input
                && price.output <= DEAREST.output
        });
        assert!(dearest);
    }

    /// A price for a million read as one for a token would stop a bot at its first answer.
    #[test]
    fn what_a_service_says_of_its_model_prices_the_turn() {
        let model = anarchy_tools::CatalogueModel {
            id: "a".to_owned(),
            name: "A".to_owned(),
            input: Some(2.0),
            cached: None,
            output: Some(8.0),
            images: false,
            efforts: Vec::new(),
            default_effort: None,
        };
        let usage = TokenUsage {
            input: 500_000,
            cached_input: 500_000,
            output: 250_000,
        };
        assert!(listed(&model, usage).is_some_and(|cost| (cost - 4.0).abs() < 1e-9));
        let unsaid = anarchy_tools::CatalogueModel {
            input: None,
            ..model
        };
        assert_eq!(listed(&unsaid, usage), None);
    }
}
