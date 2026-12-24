//! What a note calls a thing by name, as in "the car is a Fit" or "my mother, Rosa": who keeps it
//! may ask by either.

use super::words::{kind_of, tokens, usual};

/// Words between a kind and its name, at most, when a verb ties them.
const APART: usize = 6;
/// Words that tie a name to what it is.
const TIES: [&str; 8] = [
    "e", "chama", "chamado", "chamada", "is", "named", "called", "era",
];
/// Words that leave a kind and a name side by side, as in "my sister Nell".
const POSSESSIVE: [&str; 6] = ["meu", "minha", "nosso", "nossa", "my", "our"];
/// Words that put someone else between them: who is looked after "by" a doctor is not one.
const APART_FROM: [&str; 6] = ["pela", "pelo", "por", "com", "by", "with"];
/// Words before a name that say it owns what follows, so it does not name it.
const OF: [&str; 4] = ["do", "da", "de", "of"];

/// The kinds a text gives a name to, with the name.
pub(crate) fn given_in(text: &str) -> Vec<(usize, String)> {
    let words: Vec<(String, bool)> = tokens(text).collect();
    let owns = |at: usize| {
        let before = at.checked_sub(1).map(|before| words[before].0.as_str());
        before.is_some_and(|before| OF.contains(&before))
            || words.get(at + 1).is_some_and(|(next, _)| next == "s")
    };
    let mut named = Vec::new();
    for (at, (word, _)) in words.iter().enumerate() {
        let Some(kind) = kind_of(word) else {
            continue;
        };
        let first = at.saturating_sub(APART);
        let last = (at + APART + 1).min(words.len());
        for (other, (name, capital)) in words.iter().enumerate().take(last).skip(first) {
            let is_name = *capital && !usual(name) && kind_of(name).is_none() && name.len() > 1;
            if !is_name || other == at || owns(other) {
                continue;
            }
            let between = &words[at.min(other) + 1..at.max(other)];
            let has = |words: &[&str]| {
                let mut between = between.iter();
                between.any(|(word, _)| words.contains(&word.as_str()))
            };
            let beside = between
                .iter()
                .all(|(word, _)| POSSESSIVE.contains(&word.as_str()));
            let pair = (kind, name.clone());
            if (beside || has(&TIES) && !has(&APART_FROM)) && !named.contains(&pair) {
                named.push(pair);
            }
        }
    }
    named
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(text: &str) -> Vec<String> {
        given_in(text).into_iter().map(|(_, name)| name).collect()
    }

    #[test]
    fn a_name_is_taken_from_what_ties_it_and_not_from_who_owns_it() {
        assert_eq!(names("O carro é um Corolla prata"), ["corolla"]);
        assert_eq!(names("Our dog is called Biscuit"), ["biscuit"]);
        assert_eq!(names("Minha irmã Carol mora longe"), ["carol"]);
        assert_eq!(names("O pediatra do Bento é o Dr. Ramos"), ["ramos"]);
        assert_eq!(names("O Bento tem um cachorro"), Vec::<String>::new());
        assert_eq!(names("A Carol, minha irmã, mora em Lisboa"), ["carol"]);
        assert_eq!(names("A Alice é acompanhada pela Dra. Sônia"), ["sonia"]);
    }
}
