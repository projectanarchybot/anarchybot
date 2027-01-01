//! Who answers a message that names nobody: the words of the text against the name, the role and
//! the instructions of each agent. No model is asked, so it costs next to nothing.

use std::collections::{HashMap, HashSet};

use anarchy_store::{Agent, AgentId, Chosen, Why, plain};

/// Bytes of a text and of the instructions of an agent that are looked at, to stay quick.
const TEXT_LOOKED_AT: usize = 4000;
const INSTRUCTIONS_LOOKED_AT: usize = 1500;

/// What a word of each part of a profile is worth.
const NAME: u32 = 10;
const ROLE: u32 = 3;
const INSTRUCTIONS: u32 = 1;
/// How far ahead of the last one another has to be to take its place: more than a stray word of
/// the instructions.
const MARGIN: u32 = 2 * INSTRUCTIONS;

/// Letters two words have to share to be taken as forms of one.
const SHARED: usize = 4;

/// Picks among `agents`, those of a conversation in the order they came. `last` is the one asked
/// last. Absent when nothing tells them apart, as in a conversation that is just beginning.
#[must_use]
pub fn choose(text: &str, agents: &[&Agent], last: Option<&AgentId>) -> Option<Chosen> {
    let chosen = |agent_id: &AgentId, why| {
        Some(Chosen {
            agent_id: agent_id.clone(),
            why,
        })
    };
    if let [only] = agents {
        return chosen(&only.id, Why::Only);
    }
    let said = Said::of(text);
    let last = last.and_then(|last| agents.iter().find(|agent| agent.id == *last));
    let scores: Vec<u32> = agents.iter().map(|agent| said.score(agent)).collect();
    let best = scores.iter().copied().max()?;
    let mut leaders = agents
        .iter()
        .zip(&scores)
        .filter(|(_, score)| **score == best);
    let (leader, _) = leaders.next()?;
    let alone = leaders.next().is_none();
    let to_beat = last.map_or(0, |last| said.score(last));
    if alone && best >= to_beat + MARGIN {
        return chosen(&leader.id, Why::Role);
    }
    last.and_then(|last| chosen(&last.id, Why::Last))
}

/// The words of a text, found by how they begin.
struct Said {
    words: HashSet<String>,
    beginnings: HashMap<String, Vec<String>>,
}

impl Said {
    fn of(text: &str) -> Self {
        let found = word_set(text, TEXT_LOOKED_AT);
        let mut beginnings: HashMap<String, Vec<String>> = HashMap::new();
        for word in &found {
            if let Some(beginning) = beginning(word) {
                beginnings
                    .entry(beginning.to_owned())
                    .or_default()
                    .push(word.clone());
            }
        }
        Self {
            words: found,
            beginnings,
        }
    }

    /// Whether the text has this word, or another form of it.
    fn has(&self, word: &str) -> bool {
        self.words.contains(word)
            || beginning(word)
                .and_then(|beginning| self.beginnings.get(beginning))
                .is_some_and(|near| near.iter().any(|near| same(word, near)))
    }

    /// Each word of the agent counts once, for the part where it weighs most.
    fn score(&self, agent: &Agent) -> u32 {
        let profile = &agent.profile;
        let mut counted = HashSet::new();
        let mut score = 0;
        // A name is said as it is: "Ana" is not "Anual".
        words(&profile.name, usize::MAX, |word| {
            if self.words.contains(word) && counted.insert(word.to_owned()) {
                score += NAME;
            }
        });
        let parts = [
            (&profile.role, usize::MAX, ROLE),
            (&profile.instructions, INSTRUCTIONS_LOOKED_AT, INSTRUCTIONS),
        ];
        for (part, looked_at, worth) in parts {
            words(part, looked_at, |word| {
                if self.has(word) && counted.insert(word.to_owned()) {
                    score += worth;
                }
            });
        }
        score
    }
}

/// The first [`SHARED`] letters, when the word has that many.
fn beginning(word: &str) -> Option<&str> {
    let (last, c) = word.char_indices().nth(SHARED - 1)?;
    Some(&word[..last + c.len_utf8()])
}

/// "revisa" and "revisar", "testa" and "teste", "integracao" and "integracoes".
fn same(one: &str, other: &str) -> bool {
    let shared = one
        .chars()
        .zip(other.chars())
        .take_while(|(a, b)| a == b)
        .count();
    let (a, b) = (one.chars().count(), other.chars().count());
    shared >= SHARED.max(a.min(b).saturating_sub(2)) && a.abs_diff(b) <= SHARED
}

/// Hands each word that says something to `take`, without case, accents or plural. One buffer
/// serves them all: this runs over every agent for each message, and only the words kept are
/// worth a copy.
fn words(text: &str, looked_at: usize, mut take: impl FnMut(&str)) {
    let text = &text[..text.floor_char_boundary(looked_at)];
    let mut word = String::new();
    for written in text.split(|c: char| !c.is_alphanumeric()) {
        word.clear();
        word.extend(written.chars().flat_map(char::to_lowercase).map(plain));
        if word.len() < 3 || is_common(&word) {
            continue;
        }
        if word.len() > 3 && word.ends_with('s') {
            word.pop();
        }
        take(&word);
    }
}

/// Every word as it was said, small and without accents.
pub(crate) fn plain_words(text: &str) -> impl Iterator<Item = String> {
    text.split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| {
            word.chars()
                .flat_map(char::to_lowercase)
                .map(plain)
                .collect()
        })
}

/// Every word that says something, once.
pub(crate) fn word_set(text: &str, looked_at: usize) -> HashSet<String> {
    let mut found = HashSet::new();
    words(text, looked_at, |word| {
        found.insert(word.to_owned());
    });
    found
}

/// What part of `whole` is `some`, counts of words.
pub(crate) fn part(some: usize, whole: usize) -> f32 {
    #[expect(clippy::cast_precision_loss, reason = "a few hundred words at most")]
    let part = some as f32 / whole.max(1) as f32;
    part
}

/// How many words two texts have in common, and how many the shorter and both together have.
pub(crate) fn overlap(one: &str, other: &str, looked_at: usize) -> (usize, usize, usize) {
    let (one, other) = (word_set(one, looked_at), word_set(other, looked_at));
    let both = one.intersection(&other).count();
    (
        both,
        one.len().min(other.len()),
        one.len() + other.len() - both,
    )
}

/// Words too common, in Portuguese or in English, to tell one agent from another.
#[rustfmt::skip]
fn is_common(word: &str) -> bool {
    matches!(
        word,
        "que" | "com" | "para" | "por" | "uma" | "umas" | "uns" | "dos" | "das" | "nos" | "nas"
        | "aos" | "como" | "mais" | "mas" | "seu" | "sua" | "seus" | "suas" | "meu" | "minha"
        | "esse" | "essa" | "esses" | "essas" | "este" | "esta" | "isso" | "isto" | "aquilo"
        | "ele" | "ela" | "eles" | "elas" | "voce" | "nao" | "sim" | "tem" | "ter" | "ser"
        | "estao" | "sao" | "foi" | "vai" | "vou" | "pode" | "poder" | "faz" | "fazer"
        | "faca" | "feito" | "olha" | "olhe" | "veja" | "ver" | "agora" | "depois" | "antes"
        | "aqui" | "ali" | "tambem" | "tudo" | "todo" | "toda" | "todos" | "todas" | "nada"
        | "algo" | "algum" | "alguma" | "mesmo" | "mesma" | "outro" | "outra" | "sobre" | "entre"
        | "quando" | "onde" | "qual" | "quais" | "quem" | "porque" | "muito" | "pouco" | "bem"
        | "sempre" | "nunca" | "ainda" | "entao" | "coisa" | "lugar" | "vez" | "favor"
        | "obrigado" | "obrigada" | "continuar" | "continue" | "cuida" | "cuidar" | "usa"
        | "usar" | "projeto" | "codigo" | "arquivo" | "responda" | "responder" | "pessoa"
        | "the" | "and" | "for" | "with" | "that" | "this" | "these" | "those" | "you" | "your"
        | "are" | "was" | "were" | "been" | "can" | "could" | "would" | "should" | "will"
        | "have" | "has" | "had" | "not" | "but" | "from" | "into" | "about" | "what" | "when"
        | "where" | "which" | "who" | "why" | "how" | "all" | "any" | "some" | "one" | "more"
        | "also" | "too" | "very" | "just" | "now" | "then" | "there" | "here" | "please"
        | "thanks" | "thank" | "look" | "see" | "make" | "made" | "does" | "did" | "done" | "take"
        | "care" | "use" | "keep" | "always" | "never" | "same" | "other" | "its" | "our"
        | "their" | "them" | "they" | "she" | "his" | "her" | "answer" | "person" | "project"
        | "code" | "file" | "thing" | "work"
    )
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;
    use crate::mention::tests::agent;

    fn team() -> [Agent; 4] {
        [
            agent("Nina", "Escreve o servidor", "Rust, banco de dados e API."),
            agent("Ivo", "Revisa e testa", "Procura erros de segurança."),
            agent("Tobias", "Cuida das integrações", "Webhooks, Pix e e-mail."),
            agent(
                "Dora",
                "Desenha as telas",
                "Cores, botões e acessibilidade.",
            ),
        ]
    }

    fn english() -> [Agent; 3] {
        [
            agent("Ada", "Writes the server", "Database, API and migrations."),
            agent("Ben", "Reviews and tests", "Looks for security bugs."),
            agent("Cleo", "Designs the screens", "Colors, buttons and layout."),
        ]
    }

    /// Who the text goes to, after the agent in the place `last`.
    fn goes_to(agents: &[Agent], last: usize, text: &str) -> Result<(String, Why)> {
        let present: Vec<&Agent> = agents.iter().collect();
        let chosen = choose(text, &present, Some(&agents[last].id)).context("nobody")?;
        let agent = agents.iter().find(|one| one.id == chosen.agent_id);
        Ok((agent.context("unknown")?.profile.name.clone(), chosen.why))
    }

    #[test]
    fn leaves_the_last_one_when_the_text_calls_for_another() -> Result<()> {
        let (portuguese, english) = (team(), english());
        for (agents, last, text, expected) in [
            (&portuguese[..], 0, "Pode revisar essa mudança?", "Ivo"),
            (&portuguese[..], 0, "Testa isso antes de publicar", "Ivo"),
            (
                &portuguese[..],
                1,
                "O servidor está devolvendo erro 500",
                "Nina",
            ),
            (&portuguese[..], 0, "A tela de login ficou feia", "Dora"),
            (
                &portuguese[..],
                0,
                "Arruma a INTEGRAÇÃO com o banco deles",
                "Tobias",
            ),
            (&portuguese[..], 0, "Tobias, o que acha?", "Tobias"),
            (
                &portuguese[..],
                0,
                "Os botões e as cores não combinam",
                "Dora",
            ),
            (&english[..], 0, "Please review this change", "Ben"),
            (&english[..], 0, "The screen looks broken on phones", "Cleo"),
            (&english[..], 1, "The server returns a 500", "Ada"),
            (&english[..], 0, "ben, any idea?", "Ben"),
        ] {
            assert_eq!(
                goes_to(agents, last, text)?,
                (expected.to_owned(), Why::Role),
                "{text}"
            );
        }
        Ok(())
    }

    #[test]
    fn stays_with_the_last_one_otherwise() -> Result<()> {
        let (portuguese, english) = (team(), english());
        for (agents, last, text) in [
            (&portuguese[..], 1, "Obrigado, pode continuar"),
            (
                &portuguese[..],
                1,
                "Tem mais algum lugar onde isso acontece?",
            ),
            (&portuguese[..], 0, "E o reembolso?"),
            (&portuguese[..], 2, "Faz o mesmo para a assinatura"),
            // A word of the instructions alone is not clear enough.
            (&portuguese[..], 0, "E o Pix?"),
            // Two are called for as much.
            (&portuguese[..], 2, "Revisa a tela"),
            // The last one is called for too.
            (&portuguese[..], 0, "Escreve o teste no servidor"),
            (&portuguese[..], 0, "Muito bom, segue assim"),
            (&english[..], 1, "Thanks, go on"),
            (&english[..], 2, "Same thing for the subscription"),
        ] {
            let stays = (agents[last].profile.name.clone(), Why::Last);
            assert_eq!(goes_to(agents, last, text)?, stays, "{text}");
        }
        Ok(())
    }

    #[test]
    fn knows_when_there_is_nothing_to_choose() {
        let agents = team();
        let only = choose("qualquer coisa", &[&agents[1]], None);
        assert_eq!(only.map(|chosen| chosen.why), Some(Why::Only));
        let all: Vec<&Agent> = agents.iter().collect();
        assert_eq!(choose("bom dia", &all, None), None);
        assert_eq!(choose("revisa", &[], None), None);
    }
}
