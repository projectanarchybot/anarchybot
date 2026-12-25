//! Whether a page leaves no doubt of what a press would pay. Anything unsure gives none, and the
//! person is then asked: a bot only pays alone what is read here.

use anarchy_engine::Bill;

use crate::{
    fill::site_of_address,
    money::{Sum, amount_of, money_of, sums},
};

/// How a word of a button that pays or books begins, and the words of those that say it in two.
const PAYS: [&str; 17] = [
    " pagar",
    " pague",
    " pay",
    " comprar",
    " compre",
    " buy",
    " order",
    " checkout",
    " purchase",
    " book",
    " reserv",
    " encomendar",
    " finalizar",
    " concluir",
    " confirm",
    " fechar pedido",
    " fazer pedido",
];

/// What a button may also say that makes it something else than a purchase made once.
const NOT_A_PURCHASE: [&str; 15] = [
    " exclu",
    " apag",
    " delet",
    " remov",
    " cancel",
    " vend",
    " sell",
    " transfer",
    " envi",
    " send",
    " public",
    " publish",
    " assin",
    " subscri",
    " sign",
];

/// What says that something is charged again, or a part at a time.
const AGAIN: [&str; 24] = [
    " parcela",
    " installment",
    " mensal",
    " assinatura",
    " assine",
    " por mês",
    " por mes",
    " ao mês",
    " per month",
    " a month",
    " monthly",
    " subscri",
    " recorren",
    " recurring",
    " anual",
    " anuidade",
    " por ano",
    " yearly",
    " per year",
    " renova",
    " renew",
    " trial",
    " teste grátis",
    " grátis por",
];

/// What a price may be told by, after a slash: "29,90/mês". Without a number before it, it is the
/// name of a field, as "mês/ano".
const PERIODS: [&str; 9] = [
    "mês", "mes", "month", "mo", "ano", "year", "yr", "semana", "week",
];

/// Currencies that are not told apart here: with one of them on the page, the sum is not sure.
const OTHER_MONEY: [&str; 9] = [
    " chf ", " jpy ", " cny ", " ars ", " clp ", " mxn ", " cop ", " cad ", " aud ",
];
const OTHER_MARKS: [char; 4] = ['¥', '₹', '₩', '₿'];

/// What a press on `button` would pay. `totals` are what the buttons and the lines of the total
/// say, `money` the lines of the page that name a sum, and `form` all the form says.
pub(crate) fn bill(
    url: &str,
    button: &str,
    totals: &[String],
    money: &[String],
    form: &str,
) -> Option<Bill> {
    let site = site_of_address(url)?;
    let label = words(button);
    let says = |any: &[&str]| any.iter().any(|one| label.contains(one));
    if !says(&PAYS) || says(&NOT_A_PURCHASE) {
        return None;
    }
    let mut texts = totals
        .iter()
        .chain(money)
        .map(String::as_str)
        .chain([button, form]);
    if texts.any(doubtful) {
        return None;
    }
    let (currency, cents) = money_of(&amount_of(totals)?)?;
    let whole = totals.iter().all(|text| told_whole(text));
    // Nothing the form shows is more than what is asked, or in another money.
    let more = sums(form)
        .iter()
        .any(|sum| sum.currency() != currency || sum.cents > cents);
    (cents > 0 && whole && !more).then_some(Bill {
        site,
        currency,
        cents,
    })
}

/// The words of a text in small letters, each between spaces. A slash is a word of its own.
fn words(text: &str) -> String {
    let lower = text.to_lowercase().replace('/', " / ");
    let mut told = String::from(" ");
    for word in lower
        .split(|c: char| !(c.is_alphanumeric() || c == '/'))
        .filter(|word| !word.is_empty())
    {
        told.push_str(word);
        told.push(' ');
    }
    told
}

/// Whether a text speaks of charging again, of parts or of a money not known.
fn doubtful(text: &str) -> bool {
    let said = words(text);
    AGAIN
        .iter()
        .chain(&OTHER_MONEY)
        .any(|one| said.contains(one))
        || text.contains(OTHER_MARKS)
        || by_period(&said)
        || in_parts(text)
}

fn by_period(said: &str) -> bool {
    let words: Vec<_> = said.split_whitespace().collect();
    words.windows(3).any(|three| {
        let number = three[0].bytes().all(|byte| byte.is_ascii_digit());
        number && three[1] == "/" && PERIODS.contains(&three[2])
    })
}

/// Whether a text offers to pay in parts of a sum, as "12x de R$ 7,08".
fn in_parts(text: &str) -> bool {
    let lower = text.to_lowercase();
    let mut words = lower.split_whitespace().peekable();
    let mut before = "";
    while let Some(word) = words.next() {
        let times = word
            .strip_suffix('x')
            .map(|number| if number.is_empty() { before } else { number })
            .and_then(|number| number.parse::<u32>().ok());
        let of_a_sum = |next: &&str| ["de", "of"].contains(next) || next.contains(['$', '€', '£']);
        if times.is_some_and(|times| times > 1) && words.peek().is_some_and(of_a_sum) {
            return true;
        }
        before = word;
    }
    false
}

/// Whether every number with cents in a text is a sum of money, and every sum is written whole:
/// with its cents, and nothing around it that could make it another.
fn told_whole(text: &str) -> bool {
    let found = sums(text);
    let mut runs = text.split(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',')));
    let accounted = runs.all(|run| {
        let run = run.trim_end_matches(['.', ',']);
        let with_cents = matches!(run.as_bytes(), [_, .., b'.' | b',', one, two]
            if one.is_ascii_digit() && two.is_ascii_digit());
        // Where the run is in the text, as it is a part of it.
        let at = run.as_ptr().addr() - text.as_ptr().addr();
        !with_cents
            || found
                .iter()
                .any(|sum| sum.at <= at && at < sum.at + sum.shown.len())
    });
    accounted && found.iter().all(|sum| whole(text, sum))
}

fn whole(text: &str, sum: &Sum<'_>) -> bool {
    let number = sum.shown.replace(sum.mark, "");
    let number = number.trim();
    let [.., decimal @ (b'.' | b','), one, two] = number.as_bytes() else {
        return false;
    };
    if !(one.is_ascii_digit() && two.is_ascii_digit()) {
        return false;
    }
    let thousands = if *decimal == b'.' { ',' } else { '.' };
    let integer = &number[..number.len() - 3];
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    let mut groups = integer.split(thousands);
    let first = groups.next().unwrap_or_default();
    if !digits(first) || integer.contains(thousands) && first.len() > 3 {
        return false;
    }
    if !groups.all(|group| group.len() == 3 && digits(group)) {
        return false;
    }
    // A letter before the mark is another money; a number before the digits is part of them.
    let before = &text[..sum.at];
    let mark_first = sum.shown.starts_with(sum.mark);
    let joined = if mark_first {
        before.ends_with(|c: char| c.is_alphanumeric())
    } else {
        before
            .trim_end()
            .ends_with(|c: char| c.is_ascii_digit() || c == '\'')
    };
    let after = text[sum.at + sum.shown.len()..].trim_start();
    let next = after.split_whitespace().next().unwrap_or_default();
    let times = ["mil", "k", "m", "mi", "bi", "milhão", "milhões"];
    !joined
        && !after.starts_with(|c: char| c.is_ascii_digit() || c == '\'')
        && !times.contains(&next.to_lowercase().as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHOP: &str = "https://mercado.exemplo.com/checkout?cart=1";

    fn read(button: &str, totals: &[&str], form: &str) -> Option<(&'static str, u64)> {
        let totals: Vec<_> = totals.iter().map(|&text| text.to_owned()).collect();
        bill(SHOP, button, &totals, &[], form).map(|bill| (bill.currency, bill.cents))
    }

    #[test]
    fn a_sum_that_leaves_no_doubt_is_what_is_paid() {
        let sum = Some(("BRL", 18_490));
        assert_eq!(read("Pagar R$ 184,90", &["Pagar R$ 184,90"], ""), sum);
        assert_eq!(
            read(
                "Finalizar compra",
                &["Total\tR$\u{a0}184,90"],
                "Ração 10 kg R$ 169,90 Frete R$ 15,00 Total R$ 184,90 Mês/ano de validade",
            ),
            sum
        );
        assert_eq!(
            read("Book now", &["Total: US$ 1,234.50"], "Expiry month"),
            Some(("USD", 123_450))
        );
        let found = bill(
            "http://127.0.0.1:8080/x",
            "Comprar",
            &["Total 1.234,50 €".to_owned()],
            &[],
            "",
        );
        assert_eq!(
            found,
            Some(Bill {
                site: "http://127.0.0.1:8080".to_owned(),
                currency: "EUR",
                cents: 123_450
            })
        );
    }

    #[test]
    fn any_doubt_leaves_no_bill() {
        let total = &["Total R$ 184,90"];
        for button in [
            "Excluir",
            "Assinar e pagar",
            "Cancelar compra",
            "Ver mais",
            "Transferir",
        ] {
            assert_eq!(read(button, total, ""), None, "{button}");
        }
        for totals in [
            &["Total R$ 184,90", "Total R$ 190,00"][..],
            &[],
            &["Total R$ 184"],
            &["Total R$ 1 184,90"],
            &["Total R$ 184,90 mil"],
            &["Total ARS$ 184,90"],
            &["Total: 2.000,00", "Pagar R$ 10,00"],
            &["Total 12x de R$ 15,40"],
            &["Total R$ 0,00"],
        ] {
            assert_eq!(read("Pagar", totals, ""), None, "{totals:?}");
        }
        for form in [
            "R$ 184,90 por mês",
            "R$ 29,90/mês",
            "Cobrado mensalmente",
            "ou 3 x de R$ 70,00",
            "Saldo R$ 500,00",
            "US$ 10.00",
            "CHF 20",
        ] {
            assert_eq!(read("Pagar", total, form), None, "{form}");
        }
        let totals = ["Total R$ 184,90".to_owned()];
        assert_eq!(
            bill("http://loja.exemplo.com/", "Pagar", &totals, &[], ""),
            None
        );
    }
}
