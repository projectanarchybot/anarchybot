//! Which skill of a bot a request is clearly for, so that its text goes with the message and the
//! bot spends no turn reading it. In doubt it stays as it is: named in what the bot was told.

use std::collections::HashSet;

use anarchy_store::{AgentId, AgentSkill, SkillId, Store, StoreError, mistyped};
use jiff::civil::Date;

use super::{
    Known, rarity,
    words::{self, Word},
};

/// Longer than this, a skill is only named.
const LONGEST: usize = 6 * 1024;
/// A word in the name of a skill says more than one in the line about it.
const NAMED: f64 = 1.5;
/// How much a word no skill has counts against the one that has the others.
const ABSENT: f64 = 0.5;
/// What the best skill needs: this much, this far ahead of the next, and this much of what the
/// words tell apart.
const CLEAR: f64 = 1.6;
const AHEAD: f64 = 1.3;
const OF_THE_WORDS: f64 = 0.4;
/// Letters a word needs to be taken for a mistyped one: there is little else to go by here.
const MENDED_FROM: usize = 6;
/// A word in more than one in this many skills tells none apart, when there are enough of them.
const COMMON_ONE_IN: usize = 4;
const FEWEST_COMMON: usize = 3;

/// The skill that goes with a message.
#[derive(Debug, Clone)]
pub struct Fitting {
    pub id: SkillId,
    pub name: String,
    /// Absent for one too long to go with a message.
    pub text: Option<String>,
}

impl Fitting {
    pub(super) fn key(id: &SkillId) -> String {
        format!("s:{id}")
    }
}

/// The words of the name of a skill and of the line about it.
struct Said {
    name: HashSet<String>,
    about: HashSet<String>,
}

fn said(skill: &AgentSkill) -> Said {
    let of = |text: &str| {
        let words = words::tokens(text).map(|(word, _)| word);
        words.filter(|word| !words::usual(word)).collect()
    };
    Said {
        name: of(&skill.name),
        about: of(&skill.about),
    }
}

/// The skills that have a word, and whether in their name.
fn having(skills: &[Said], word: &Word) -> Vec<(usize, bool)> {
    let find = |matches: &dyn Fn(&String) -> bool| -> Vec<(usize, bool)> {
        let skills = skills.iter().enumerate();
        skills
            .filter_map(|(at, skill)| {
                let named = skill.name.iter().any(matches);
                (named || skill.about.iter().any(matches)).then_some((at, named))
            })
            .collect()
    };
    let exact = find(&|one| word.forms.contains(one));
    if exact.is_empty() && word.typed.chars().count() >= MENDED_FROM {
        find(&|one| mistyped(&word.typed, one))
    } else {
        exact
    }
}

/// Which skill the words are clearly for.
fn chosen(skills: &[AgentSkill], message: &str, today: Date) -> Option<usize> {
    let said: Vec<Said> = skills.iter().map(said).collect();
    let count = u32::try_from(skills.len()).unwrap_or(u32::MAX);
    let common = (skills.len() / COMMON_ONE_IN).max(FEWEST_COMMON);
    // What each skill scores, and how much of the words it has.
    let mut scores = vec![(0.0, 0.0); skills.len()];
    let mut total = 0.0;
    for word in words::of(message, today) {
        if word.day || word.typed.chars().all(char::is_numeric) {
            continue;
        }
        let having = having(&said, &word);
        if having.is_empty() {
            total += ABSENT;
            continue;
        }
        if having.len() > common {
            continue;
        }
        let share = rarity(u32::try_from(having.len()).unwrap_or(u32::MAX), count);
        total += share;
        for (at, named) in having {
            scores[at].0 += share * if named { NAMED } else { 1.0 };
            scores[at].1 += share;
        }
    }
    let (best, (score, has)) = scores
        .iter()
        .copied()
        .enumerate()
        .max_by(|one, other| one.1.0.total_cmp(&other.1.0))?;
    let next = scores
        .iter()
        .enumerate()
        .filter(|(at, _)| *at != best)
        .map(|(_, one)| one.0)
        .fold(0.0, f64::max);
    (score >= CLEAR && score >= next * AHEAD && has >= total * OF_THE_WORDS).then_some(best)
}

/// The skill of a bot that goes with a message, when one is clearly for it and was not given yet.
///
/// # Errors
///
/// Fails when the database cannot be read.
pub async fn fitting_skill(
    store: &Store,
    agent_id: AgentId,
    message: &str,
    today: Date,
    known: Known<'_>,
) -> Result<Option<Fitting>, StoreError> {
    let skills = store.skills_of(agent_id.clone()).await?;
    let Some(skill) = chosen(&skills, message, today).map(|at| &skills[at]) else {
        return Ok(None);
    };
    if known.given.contains(&Fitting::key(&skill.id)) {
        return Ok(None);
    }
    let Some((id, text)) = store.skill_of(agent_id, &skill.name).await? else {
        return Ok(None);
    };
    Ok(Some(Fitting {
        id,
        name: skill.name.clone(),
        text: (text.len() <= LONGEST).then_some(text),
    }))
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn skill(name: &str, about: &str) -> AgentSkill {
        AgentSkill {
            id: SkillId::random(),
            name: name.to_owned(),
            about: about.to_owned(),
        }
    }

    #[test]
    fn a_skill_goes_with_a_request_only_when_it_is_clearly_the_one() {
        let skills = [
            skill("Orçar uma encomenda", "Calcula o preço de um bolo"),
            skill("Legenda para foto", "Escreve a legenda de uma foto"),
            skill("Arrumar a mala", "Faz a lista da viagem"),
        ];
        let chosen = |message| chosen(&skills, message, date(2026, 12, 23));

        assert_eq!(chosen("faz o orçamento de uma encomenda de bolo"), Some(0));
        assert_eq!(chosen("preciso de uma legenda pra foto"), Some(1));
        // One word of the line about it is not enough to say which.
        assert_eq!(chosen("comprei um bolo ontem na esquina"), None);
        assert_eq!(chosen("bom dia"), None);
    }
}
