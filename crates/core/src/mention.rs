use anarchy_store::{Agent, AgentId};

/// The agents a text calls with `@name`, in the order it calls them.
pub(crate) fn called(text: &str, agents: &[Agent]) -> Vec<AgentId> {
    let mut called = Vec::new();
    for (at, _) in text.match_indices('@') {
        // An e-mail address is not a call.
        let before = text[..at].chars().next_back();
        if before.is_some_and(|before| is_name_char(before) || before == '.') {
            continue;
        }
        push_at(&mut called, &text[at + 1..], agents);
    }
    called
}

/// The agents a text names, with `@` or without, in the order it names them: how one is called
/// in a meeting, by voice as in writing.
pub(crate) fn named<'a>(text: &str, agents: impl IntoIterator<Item = &'a Agent>) -> Vec<AgentId> {
    let agents: Vec<&Agent> = agents.into_iter().collect();
    let mut named = Vec::new();
    let mut before = None;
    for (at, letter) in text.char_indices() {
        if !before.is_some_and(is_name_char) {
            push_at(&mut named, &text[at..], agents.iter().copied());
        }
        before = Some(letter);
    }
    named
}

/// Adds the agent whose name begins `text`, when it is not there yet.
fn push_at<'a>(found: &mut Vec<AgentId>, text: &str, agents: impl IntoIterator<Item = &'a Agent>) {
    let agent = agents
        .into_iter()
        .filter(|agent| !agent.removed && begins_with_name(text, &agent.profile.name))
        // Between "Ana" and "Ana Clara", the person meant the longer one.
        .max_by_key(|agent| agent.profile.name.len());
    if let Some(agent) = agent
        && !found.contains(&agent.id)
    {
        found.push(agent.id.clone());
    }
}

pub(crate) fn begins_with_name(text: &str, name: &str) -> bool {
    let mut text = text.chars();
    let matches = name.chars().all(|expected| {
        text.next()
            .is_some_and(|found| found.to_lowercase().eq(expected.to_lowercase()))
    });
    matches && !text.next().is_some_and(is_name_char)
}

fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-'
}

#[cfg(test)]
pub(crate) mod tests {
    use anarchy_store::{Autonomy, Care, Color, Engine, Profile, Shape, Teamwork, Tools, Voice};

    use super::*;

    /// An agent of which only these three matter.
    pub(crate) fn agent(name: &str, role: &str, instructions: &str) -> Agent {
        Agent {
            id: AgentId::random(),
            profile: Profile {
                name: name.to_owned(),
                role: role.to_owned(),
                instructions: instructions.to_owned(),
                engine: Engine::Codex,
                model: String::new(),
                folder: None,
                shape: Shape::Shield,
                color: Color::Blue,
                autonomy: Autonomy::Ask,
                tools: Tools::default(),
                limit_usd: None,
                team: Teamwork::default(),
                care: Care::default(),
                voice: Voice::default(),
            },
            removed: false,
            retired: false,
            paused_until: None,
            persona: None,
            plain: false,
        }
    }

    fn names(text: &str) -> Vec<String> {
        let mut agents: Vec<_> = ["Nina", "Ivo", "Ana", "Ana Clara", "José", "Dora"]
            .map(|name| Agent {
                removed: name == "Dora",
                ..agent(name, "", "")
            })
            .into();
        let called = called(text, &agents);
        agents.sort_by_key(|agent| called.iter().position(|id| *id == agent.id));
        agents
            .into_iter()
            .filter(|agent| called.contains(&agent.id))
            .map(|agent| agent.profile.name)
            .collect()
    }

    #[test]
    fn finds_who_is_called_in_order_and_once() {
        assert_eq!(names("@Ivo, revisa. @nina e @IVO também"), ["Ivo", "Nina"]);
        assert_eq!(names("(@José)"), ["José"]);
        assert_eq!(names("@Ana Clara, veja"), ["Ana Clara"]);
        assert_eq!(names("@Ana, veja"), ["Ana"]);
    }

    #[test]
    fn does_not_call_anyone_by_accident() {
        for text in ["Nina", "ana@nina", "@Ninas", "@Dora", "@", "@ Nina"] {
            assert_eq!(names(text), [""; 0], "{text}");
        }
    }
}
