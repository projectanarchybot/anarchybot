//! The code a site sends by e-mail: which sender is the site, and which number of the message is
//! the code. Only numbers are taken from a message: nothing else in it is followed or opened.

/// What a message that carries a code says, in small letters.
const SPEAKS_OF_A_CODE: [&str; 14] = [
    "code",
    "código",
    "codigo",
    "verification",
    "verificação",
    "verificacao",
    "passcode",
    "one-time",
    "otp",
    "token",
    "uso único",
    "pin:",
    "seu pin",
    "your pin",
];
/// The first label of an address where one signs in, which is not who sends the messages.
const WHERE_ONE_SIGNS_IN: [&str; 14] = [
    "login", "signin", "sso", "auth", "id", "account", "accounts", "conta", "contas", "entrar",
    "acesso", "secure", "my", "app",
];
/// The second label of the addresses of a country, which alone is nobody's domain.
const OF_A_COUNTRY: [&str; 7] = ["com", "co", "net", "org", "gov", "edu", "ac"];
const SHORTEST: usize = 4;
const LONGEST: usize = 8;

/// The host of a site as passwords are kept for it: scheme, host and port.
fn host_of(site: &str) -> &str {
    let host = site.split_once("://").map_or(site, |(_, host)| host);
    host.rsplit_once(':')
        .filter(|(_, port)| port.bytes().all(|byte| byte.is_ascii_digit()))
        .map_or(host, |(host, _)| host)
}

/// The domain a sign-in page belongs to: what is above `login.` and its like, but never a part
/// anybody may have a domain under, such as `com.br`. There is no list of those here, so the
/// common ones of countries are told by their shape.
fn domain_of(host: &str) -> &str {
    let Some((first, rest)) = host.split_once('.') else {
        return host;
    };
    let Some((second, last)) = rest.rsplit_once('.') else {
        return host;
    };
    let second = second.rsplit('.').next().unwrap_or(second);
    let of_a_country =
        last.len() == 2 && rest.matches('.').count() == 1 && OF_A_COUNTRY.contains(&second);
    if WHERE_ONE_SIGNS_IN.contains(&first) && !of_a_country {
        rest
    } else {
        host
    }
}

/// Whether a sender is of the domain of a site: that domain itself or one under it.
pub(super) fn is_from(address: &str, site: &str) -> bool {
    let Some((_, sender)) = address.rsplit_once('@') else {
        return false;
    };
    let sender = sender.trim_end_matches('.').to_ascii_lowercase();
    let domain = domain_of(host_of(site));
    sender == domain
        || sender
            .strip_suffix(domain)
            .is_some_and(|above| above.ends_with('.'))
}

fn speaks_of_a_code(line: &str) -> bool {
    let line = line.to_lowercase();
    SPEAKS_OF_A_CODE.iter().any(|said| line.contains(said))
}

/// The groups of digits of a word, or `None` for one that is something else: an address, a price,
/// a date, an hour or a name with digits in it.
fn digits_of(word: &str) -> Option<&str> {
    if word.contains("://") || word.contains("www.") || word.contains('@') {
        return None;
    }
    // What is around a code in a sentence.
    let word = word.trim_matches(|c: char| {
        matches!(
            c,
            '.' | ',' | ':' | ';' | '!' | '?' | '(' | ')' | '[' | ']' | '"' | '\'' | '*' | '-'
        )
    });
    let whole = !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_digit());
    let halves = word.split_once('-').is_some_and(|(one, other)| {
        one.len() == other.len()
            && (3..=4).contains(&one.len())
            && one
                .bytes()
                .chain(other.bytes())
                .all(|byte| byte.is_ascii_digit())
    });
    (whole || halves).then_some(word)
}

/// The numbers of a line that may be codes.
fn numbers_of(line: &str) -> Vec<String> {
    let words: Vec<_> = line.split_whitespace().collect();
    let mut found = Vec::new();
    let mut at = 0;
    while at < words.len() {
        let before = at.checked_sub(1).map(|before| words[before]);
        // What comes after a sign of money is a price, and after `+` a telephone.
        let is_other = before.is_some_and(|before| {
            before.ends_with('$') || matches!(before, "€" | "£") || before.starts_with('+')
        });
        let Some(mut number) = digits_of(words[at]).map(|one| one.replace('-', "")) else {
            at += 1;
            continue;
        };
        // Written in two halves, such as `123 456`.
        if let Some(half) = words.get(at + 1).and_then(|next| digits_of(next))
            && half.len() == number.len()
            && (3..=4).contains(&number.len())
        {
            number.push_str(half);
            at += 1;
        }
        at += 1;
        if !is_other && (SHORTEST..=LONGEST).contains(&number.len()) {
            found.push(number);
        }
    }
    found
}

/// A year, such as the one a message is signed with.
fn is_year(number: &str) -> bool {
    number.len() == 4 && (number.starts_with("19") || number.starts_with("20"))
}

/// The different numbers of a message that may be its code: those of a line that speaks of a code,
/// and those that stand alone on theirs. A message that speaks of none has none. More than one is
/// for the person to choose.
pub(super) fn codes(subject: &str, text: &str) -> Vec<String> {
    let lines = || std::iter::once(subject).chain(text.lines()).map(str::trim);
    if !lines().any(speaks_of_a_code) {
        return Vec::new();
    }
    let mut codes = Vec::new();
    for line in lines() {
        let numbers = numbers_of(line);
        let alone = numbers.len() == 1
            && line
                .chars()
                .all(|c| c.is_ascii_digit() || c.is_whitespace() || "-*.".contains(c));
        if !alone && !speaks_of_a_code(line) {
            continue;
        }
        for number in numbers {
            if (alone || !is_year(&number)) && !codes.contains(&number) {
                codes.push(number);
            }
        }
    }
    codes
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::*;

    #[test]
    fn a_sender_is_of_the_domain_of_the_site_or_it_is_not() -> Result<()> {
        for (sender, site) in [
            ("aviso@loja.example", "https://loja.example"),
            ("aviso@Mail.Loja.Example", "https://loja.example:8443"),
            ("aviso@loja.example", "https://login.loja.example"),
            ("aviso@em.loja.com.br", "https://conta.loja.com.br"),
            ("aviso@localhost", "http://localhost:5173"),
        ] {
            ensure!(is_from(sender, site), "{sender} {site}");
        }
        for (sender, site) in [
            ("aviso@loja.example.evil.test", "https://loja.example"),
            ("aviso@evilloja.example", "https://loja.example"),
            ("aviso@loja-example.test", "https://loja.example"),
            ("loja.example@evil.test", "https://loja.example"),
            ("loja.example", "https://loja.example"),
            // Not a sign-in address: its parent may be another one's.
            ("aviso@host.example", "https://maria.host.example"),
            // A parent nobody owns alone.
            ("aviso@outra.com.br", "https://conta.com.br"),
            ("aviso@com.br", "https://login.com.br"),
            ("aviso@banco.example", "https://loja.example"),
        ] {
            ensure!(!is_from(sender, site), "{sender} {site}");
        }
        Ok(())
    }

    #[test]
    fn the_code_of_a_message_is_found_and_other_numbers_are_not() -> Result<()> {
        for (subject, text, code) in [
            ("Seu código é 482913", "Olá, Ana.", "482913"),
            (
                "Entrar na loja",
                "Use este código para entrar:\n\n482913\n\nVale por 10 minutos.\n© 2026 Loja",
                "482913",
            ),
            ("Your verification code", "Code: 482 913.", "482913"),
            ("Sign in", "Your one-time passcode is 4829-1307", "48291307"),
            ("Código 2026", "Pedido 77 de R$ 1.234,00", ""),
            ("Seu código", "  2024  ", "2024"),
        ] {
            let found = codes(subject, text);
            let wanted: Vec<_> = code.split_whitespace().collect();
            ensure!(found == wanted, "{subject}: {found:?}");
        }
        // Without a word of a code, or with what is only other numbers, there is none.
        for (subject, text) in [
            ("Seu pedido 482913", "Chega amanhã."),
            (
                "Código de defesa do cliente",
                "Código de atendimento: ligue +55 11 90000-0000 ou pague R$ 4829 até 12/12/2026 \
                 às 10:30.\nCódigo no link https://loja.example/c/482913 e a2c4829z13",
            ),
        ] {
            let found = codes(subject, text);
            ensure!(found.is_empty(), "{subject}: {found:?}");
        }
        let two = codes("Seu código", "Código novo: 111222\nCódigo antigo: 333444");
        ensure!(two == ["111222", "333444"], "{two:?}");
        Ok(())
    }
}
