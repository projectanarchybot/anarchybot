//! A meeting as it is first marked: who conducts it, its name and an agenda made from who sits
//! in it, in the language of the person. They change it as they like.

use anarchy_store::{
    Agent, AgentId, ConversationId, Every, Language, MeetingId, MeetingState, NewMeeting, NewTopic,
    PersonId,
};
use jiff::{Timestamp, tz::TimeZone};

use crate::{CoreError, Inner};

/// Minutes of looking at what was agreed, of the part of a bot and of what comes next.
const RECAP: u32 = 1;
const PART: u32 = 3;
const NEXT: u32 = 5;
/// The longest name of a topic, in letters.
const TITLE: usize = 120;

struct Words {
    recap: &'static str,
    next: &'static str,
    news: fn(&str) -> String,
    daily: &'static str,
    /// Of the meeting of each day of a week, Monday first.
    week: [&'static str; 7],
}

const PT: Words = Words {
    recap: "O que combinamos na última",
    next: "Próximos passos",
    news: |name| format!("Novidades de {name}"),
    daily: "Reunião diária",
    week: [
        "Reunião de segunda",
        "Reunião de terça",
        "Reunião de quarta",
        "Reunião de quinta",
        "Reunião de sexta",
        "Reunião de sábado",
        "Reunião de domingo",
    ],
};

const EN: Words = Words {
    recap: "What we agreed last time",
    next: "Next steps",
    news: |name| format!("News from {name}"),
    daily: "Daily meeting",
    week: [
        "Monday meeting",
        "Tuesday meeting",
        "Wednesday meeting",
        "Thursday meeting",
        "Friday meeting",
        "Saturday meeting",
        "Sunday meeting",
    ],
};

const ES: Words = Words {
    recap: "Lo que acordamos la última vez",
    next: "Próximos pasos",
    news: |name| format!("Novedades de {name}"),
    daily: "Reunión diaria",
    week: [
        "Reunión del lunes",
        "Reunión del martes",
        "Reunión del miércoles",
        "Reunión del jueves",
        "Reunión del viernes",
        "Reunión del sábado",
        "Reunión del domingo",
    ],
};

fn words(language: Language) -> &'static Words {
    match language {
        Language::Pt => &PT,
        Language::Es => &ES,
        Language::En => &EN,
    }
}

pub(super) fn recap_title(language: Language) -> String {
    words(language).recap.to_owned()
}

/// What a meeting is called: by the day it comes back on, or by today's for one of today.
pub(super) fn title(
    language: Language,
    every: Every,
    weekday: u8,
    zone: &str,
) -> Result<String, CoreError> {
    let words = words(language);
    let day = match every {
        Every::Day => return Ok(words.daily.to_owned()),
        Every::Week => weekday,
        Every::Once => today(zone)?,
    };
    let day = usize::from(day.saturating_sub(1)) % words.week.len();
    Ok(words.week[day].to_owned())
}

/// The day of the week it is now, 1 being Monday.
pub(super) fn today(zone: &str) -> Result<u8, CoreError> {
    let zone = TimeZone::get(zone).map_err(|_| CoreError::Invalid("there is no such time zone"))?;
    let weekday = Timestamp::now().to_zoned_datetime(zone).weekday();
    Ok(weekday.to_monday_one_offset().unsigned_abs())
}

/// What a bot takes care of, as the name of its topic.
fn part_of(agent: &Agent, words: &Words) -> String {
    let mut letters = agent.profile.role.trim().chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).take(TITLE).collect(),
        None => (words.news)(&agent.profile.name),
    }
}

impl Inner {
    pub(super) async fn drafted(
        &self,
        conversation_id: ConversationId,
        zone: &str,
        by: PersonId,
    ) -> Result<NewMeeting, CoreError> {
        let weekday = today(zone)?;
        let (conversation, agents, meetings) = tokio::try_join!(
            self.store.conversation(conversation_id.clone()),
            self.team_of(Some(by.clone())),
            self.store.meetings(conversation_id.clone()),
        )?;
        let main = self.assistant_of(&by).await?;
        let language = self.language_of(by.clone()).await?;
        // In the order they sit in the conversation.
        let seated: Vec<&Agent> = conversation
            .agent_ids
            .iter()
            .filter_map(|id| agents.iter().find(|agent| agent.id == *id))
            .filter(|agent| !agent.removed && !agent.retired)
            .collect();
        // The main bot of the person conducts, when it is there.
        let chair = seated
            .iter()
            .find(|agent| Some(&agent.id) == main.as_ref())
            .or_else(|| seated.first())
            .ok_or(CoreError::Invalid("a meeting needs a bot"))?;
        let words = words(language);
        let topic = |title: String, agent_id: Option<AgentId>, minutes, recap| NewTopic {
            title,
            agent_id,
            minutes,
            recap,
        };
        let looks_back = meetings
            .iter()
            .any(|meeting| meeting.state == MeetingState::Ended);
        let mut topics = Vec::new();
        if looks_back {
            let chair = Some(chair.id.clone());
            topics.push(topic(words.recap.to_owned(), chair, RECAP, true));
        }
        // One alone has a part of its own; else the one that conducts only conducts.
        let parts = seated
            .iter()
            .filter(|agent| seated.len() == 1 || agent.id != chair.id);
        topics.extend(parts.map(|agent| {
            let owner = Some(agent.id.clone());
            topic(part_of(agent, words), owner, PART, false)
        }));
        topics.push(topic(words.next.to_owned(), None, NEXT, false));
        Ok(NewMeeting {
            id: MeetingId::random(),
            conversation_id,
            title: title(language, Every::Once, weekday, zone)?,
            chair: chair.id.clone(),
            person_id: by,
            bots: seated.iter().map(|agent| agent.id.clone()).collect(),
            topics,
            weekday,
            zone: zone.to_owned(),
        })
    }
}
