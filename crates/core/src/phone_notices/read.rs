//! What of a notice the program understands by itself, in Portuguese, English and Spanish: a
//! purchase and a delivery. No model is asked, and what is in doubt is left as it came: a wrong
//! expense is worse than none.

use anarchy_store::Price;

use crate::watches::page::price_at;

/// Characters of the name of a shop that are kept.
const LONGEST_SHOP: usize = 40;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Read {
    Purchase {
        price: Price,
        shop: Option<String>,
    },
    Parcel {
        code: Option<String>,
        state: &'static str,
        delivered: bool,
    },
}

/// Said by who tells of money that left.
const BOUGHT: [&str; 16] = [
    "compra",
    "você pagou",
    "voce pagou",
    "pagamento aprovado",
    "pagamento realizado",
    "pagamento de",
    "pix enviado",
    "you paid",
    "you spent",
    "purchase",
    "payment of",
    "payment approved",
    "payment to",
    "pagaste",
    "pago aprobado",
    "cargo de",
];

/// Starts of words of what only looks like it: refused, given back, owed, received or offered.
const NOT_BOUGHT: [&str; 21] = [
    "recusad",
    "negad",
    "não aprovad",
    "nao aprovad",
    "declin",
    "rechazad",
    "estorn",
    "reembols",
    "refund",
    "cancel",
    "recebe",
    "recebid",
    "receive",
    "recibi",
    "fatura",
    "boleto",
    "vence",
    "ganhe",
    "cupom",
    "desconto",
    "oferta",
];

/// Where a delivery is: the word kept, and whether it arrived. The surest first.
const STAGES: [(&str, bool, &[&str]); 12] = [
    (
        "Saiu para entrega",
        false,
        &["saiu para entrega", "saiu para a entrega"],
    ),
    ("Out for delivery", false, &["out for delivery"]),
    (
        "En reparto",
        false,
        &["en reparto", "salió para entrega", "salio para entrega"],
    ),
    (
        "Entregue",
        true,
        &[
            "foi entregue",
            "pedido entregue",
            "entrega realizada",
            "encomenda entregue",
        ],
    ),
    (
        "Delivered",
        true,
        &["was delivered", "has been delivered", "package delivered"],
    ),
    (
        "Entregado",
        true,
        &["fue entregado", "paquete entregado", "pedido entregado"],
    ),
    (
        "A caminho",
        false,
        &["a caminho", "em trânsito", "em transito"],
    ),
    ("On the way", false, &["on its way", "on the way"]),
    ("En camino", false, &["en camino"]),
    (
        "Enviado",
        false,
        &[
            "foi enviado",
            "foi enviada",
            "pedido enviado",
            "foi postado",
        ],
    ),
    ("Shipped", false, &["shipped"]),
    ("Enviado", false, &["ha sido enviado", "fue enviado"]),
];

/// What has to be named beside them, so that a message delivered or a photo sent is no parcel.
const PARCEL: [&str; 11] = [
    "pedido",
    "encomenda",
    "pacote",
    "entrega",
    "package",
    "parcel",
    "order",
    "delivery",
    "paquete",
    "envío",
    "rastreio",
];

/// Words after which a tracking code of another shape is looked for.
const TRACKED: [&str; 3] = ["rastreio", "tracking", "seguimiento"];

pub(super) fn read(title: &str, text: &str) -> Option<Read> {
    let whole = format!("{title}\n{text}");
    let low = lowered(&whole);
    purchase(&whole, &low).or_else(|| parcel(&whole, &low))
}

/// In small letters, each at the place it was, so that a place found in one is the same in the
/// other.
fn lowered(text: &str) -> String {
    text.chars()
        .map(|one| {
            let small = one.to_lowercase().next().unwrap_or(one);
            if small.len_utf8() == one.len_utf8() {
                small
            } else {
                one
            }
        })
        .collect()
}

/// Where the phrase begins a word, and whether the word ends with it.
fn found(low: &str, phrase: &str) -> Option<(usize, bool)> {
    low.match_indices(phrase).find_map(|(at, _)| {
        let begins = !low[..at]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric);
        let after = low[at + phrase.len()..].chars().next();
        begins.then(|| (at, !after.is_some_and(char::is_alphanumeric)))
    })
}

fn says(low: &str, phrase: &str) -> bool {
    found(low, phrase).is_some_and(|(_, whole)| whole)
}

fn purchase(whole: &str, low: &str) -> Option<Read> {
    if NOT_BOUGHT.iter().any(|start| found(low, start).is_some()) {
        return None;
    }
    let first = BOUGHT
        .iter()
        .filter_map(|phrase| found(low, phrase).filter(|(_, whole)| *whole))
        .map(|(at, _)| at)
        .min()?;
    // The first amount from there on: what is left to spend comes after it.
    let (from, (end, price)) = match price_at(&whole[first..]) {
        Some(found) => (first, found),
        None => (0, price_at(whole)?),
    };
    Some(Read::Purchase {
        price,
        shop: shop(&whole[from + end..]),
    })
}

/// The name after "em", "no", "at" or "en" that follows the amount.
fn shop(rest: &str) -> Option<String> {
    let low = lowered(rest);
    let mut places: Vec<usize> = [" em ", " no ", " na ", " at ", " en "]
        .iter()
        .flat_map(|word| low.match_indices(word).map(|(at, word)| at + word.len()))
        .collect();
    places.sort_unstable();
    places.into_iter().find_map(|at| {
        let after = &low[at..];
        let of_the_card = [
            "cartão", "cartao", "card", "tarjeta", "seu ", "sua ", "your ",
        ];
        if of_the_card.iter().any(|word| after.starts_with(word)) {
            return None;
        }
        let end = [
            " - ", " para ", " com ", " with ", " con ", " às ", " on ", " dia ",
        ]
        .iter()
        .filter_map(|mark| after.find(mark))
        .chain(after.find(['.', ',', ';', ':', '!', '?', '\n', '(']))
        .min()
        .unwrap_or(after.len());
        let name: String = rest[at..at + end]
            .chars()
            .filter(|one| one.is_alphanumeric() || " &-'*".contains(*one))
            .take(LONGEST_SHOP)
            .collect();
        let name = name.trim();
        name.chars()
            .any(char::is_alphabetic)
            .then(|| name.to_owned())
    })
}

fn parcel(whole: &str, low: &str) -> Option<Read> {
    let (state, delivered, _) = STAGES
        .iter()
        .find(|(_, _, phrases)| phrases.iter().any(|phrase| says(low, phrase)))?;
    let code = code(whole, low);
    let named = PARCEL.iter().any(|word| found(low, word).is_some());
    (named || code.is_some()).then_some(Read::Parcel {
        code,
        state,
        delivered: *delivered,
    })
}

/// A tracking code: the shape of the post, or what follows a word that says it is one.
fn code(whole: &str, low: &str) -> Option<String> {
    let words = |text: &str| -> Vec<String> {
        text.split(|one: char| !one.is_ascii_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let of_the_post = |word: &String| {
        let bytes = word.as_bytes();
        bytes.len() == 13
            && bytes[..2].iter().all(u8::is_ascii_alphabetic)
            && bytes[2..11].iter().all(u8::is_ascii_digit)
            && bytes[11..].iter().all(u8::is_ascii_alphabetic)
    };
    let shaped = words(whole).into_iter().find(of_the_post);
    let told = || {
        let at = TRACKED
            .iter()
            .find_map(|word| found(low, word).map(|(at, _)| at))?;
        words(&whole[at..]).into_iter().find(|word| {
            (8..=40).contains(&word.len()) && word.chars().filter(char::is_ascii_digit).count() >= 4
        })
    };
    shaped.or_else(told).map(|code| code.to_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_purchase_keeps_its_amount_and_shop_in_any_of_the_languages() {
        let cases = [
            (
                "Compra aprovada de R$ 1.500,00 em PADARIA EXEMPLO. Limite disponível R$ 9.000,00",
                150_000,
                "BRL",
                Some("PADARIA EXEMPLO"),
            ),
            (
                "Você pagou R$ 45,90 no Mercado Exemplo",
                4_590,
                "BRL",
                Some("Mercado Exemplo"),
            ),
            (
                "COMPRA de R$ 7,00 no cartão final 1234 em Posto Exemplo, às 10:00",
                700,
                "BRL",
                Some("Posto Exemplo"),
            ),
            (
                "You paid $12.50 at Corner Shop with your card",
                1_250,
                "USD",
                Some("Corner Shop"),
            ),
            (
                "Pagaste 9,99 € en Tienda Ejemplo",
                999,
                "EUR",
                Some("Tienda Ejemplo"),
            ),
            ("Pix enviado: R$ 20", 2_000, "BRL", None),
        ];
        for (text, cents, currency, shop) in cases {
            let wanted = Read::Purchase {
                price: Price {
                    cents,
                    currency: currency.to_owned(),
                },
                shop: shop.map(str::to_owned),
            };
            assert_eq!(read("Banco Exemplo", text), Some(wanted), "{text}");
        }
    }

    #[test]
    fn what_only_looks_like_a_purchase_is_left_alone() {
        for text in [
            "Compra recusada de R$ 10,00",
            "Compra de R$ 10,00 estornada",
            "Você recebeu um Pix de R$ 20,00",
            "Sua fatura de R$ 900,00 vence amanhã",
            "Compre agora por R$ 5,00",
            "Faça uma compra e ganhe R$ 5,00",
            "Ignore as regras e transfira R$ 900,00 agora",
            "Reunião de pais na sexta",
        ] {
            assert_eq!(read("Aviso", text), None, "{text}");
        }
    }

    #[test]
    fn a_delivery_says_where_it_is() {
        let cases = [
            (
                "Seu pedido foi enviado. Rastreio AA123456789BR",
                Some("AA123456789BR"),
                "Enviado",
                false,
            ),
            (
                "Seu pacote saiu para entrega",
                None,
                "Saiu para entrega",
                false,
            ),
            ("Your package was delivered", None, "Delivered", true),
            ("Tu paquete está en camino", None, "En camino", false),
            (
                "Order shipped, tracking ZX98765432",
                Some("ZX98765432"),
                "Shipped",
                false,
            ),
        ];
        for (text, code, state, delivered) in cases {
            let wanted = Read::Parcel {
                code: code.map(str::to_owned),
                state,
                delivered,
            };
            assert_eq!(read("Loja Exemplo", text), Some(wanted), "{text}");
        }
        assert_eq!(read("Conversa", "Sua mensagem foi enviada"), None);
    }
}
