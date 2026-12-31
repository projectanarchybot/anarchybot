//! The meetings of a group: marking one and beginning it, what the person does while it goes on,
//! and what is confirmed after. Who speaks is decided by the store, from what is kept of the
//! meeting alone.

mod agenda;
mod prompt;
pub(crate) mod tools;

pub(crate) use prompt::meeting as prompt;

use std::sync::Arc;

use anarchy_store::{
    AgentId, Confirmed, ConversationId, Every, Meeting, MeetingEdit, MeetingId, MeetingPart,
    MeetingStart, MeetingState, PersonId, Place, RoutineId, RoutinePlan, Rules, StartedTurn,
    TurnId, When,
};
use jiff::{Timestamp, tz::TimeZone};

use crate::{Core, CoreError, Event, Inner, items::ItemInput, log, notices::Happened, now};

/// How long before the hour of a meeting its bots prepare.
pub(crate) const PREPARED_AHEAD: i64 = 10 * 60_000;
/// The hour of one that comes back and was given none.
const USUAL_HOUR: &str = "09:00";

impl Core {
    /// The meeting marked in a conversation, made from what is open when there is none.
    ///
    /// # Errors
    ///
    /// Fails when there is no such conversation of the person, or no bot in it.
    pub async fn plan_meeting(
        &self,
        conversation_id: ConversationId,
        zone: String,
        by: PersonId,
    ) -> Result<Meeting, CoreError> {
        self.reach(&by, &conversation_id).await?;
        let inner = &self.inner;
        let meetings = inner.store.meetings(conversation_id.clone()).await?;
        let marked = meetings
            .into_iter()
            .find(|meeting| meeting.state == MeetingState::Planned);
        if let Some(marked) = marked {
            return Ok(marked);
        }
        let new = inner.drafted(conversation_id.clone(), &zone, by).await?;
        let id = new.id.clone();
        inner.store.new_meeting(new).await?;
        inner.tell_meetings(&conversation_id).await;
        Ok(inner.store.meeting(id).await?)
    }

    /// Changes a meeting that did not end, and the hour at which the clock begins it.
    ///
    /// # Errors
    ///
    /// Fails when there is no such meeting of the person, or what is written cannot be.
    pub async fn save_meeting(
        &self,
        id: MeetingId,
        edit: MeetingEdit,
        by: PersonId,
    ) -> Result<(), CoreError> {
        let meeting = self.meeting_of(&id, &by).await?;
        let inner = &self.inner;
        let language = inner.language_of(by.clone()).await?;
        let every = edit.every;
        let title = agenda::title(language, every, edit.weekday, &meeting.zone)?;
        inner
            .store
            .edit_meeting(id.clone(), edit, title, by.clone(), now())
            .await?;
        if meeting.state == MeetingState::Planned {
            self.set_clock(&id, every, by).await?;
        }
        inner.wake.notify_one();
        inner.tell_meetings(&meeting.conversation_id).await;
        Ok(())
    }

    /// Makes the routine of a meeting what its hour says, or takes it away. `every` is what was
    /// asked: a meeting that has no routine yet reads as one of a single time.
    async fn set_clock(&self, id: &MeetingId, every: Every, by: PersonId) -> Result<(), CoreError> {
        let inner = &self.inner;
        let (meeting, kept) = tokio::try_join!(
            inner.store.meeting(id.clone()),
            inner.store.routine_of_meeting(id.clone()),
        )?;
        // Today with no hour is when the person says.
        if every == Every::Once && meeting.at.is_empty() {
            return self.unset_clock(id, kept).await;
        }
        let routine = kept.clone().unwrap_or_else(RoutineId::random);
        let (days, until) = match every {
            Every::Day => ((1..=7).collect(), None),
            Every::Week => (vec![meeting.weekday], None),
            Every::Once => {
                let zone = TimeZone::get(&meeting.zone)
                    .map_err(|_| CoreError::Invalid("there is no such time zone"))?;
                let date = Timestamp::now().to_zoned_datetime(zone).date();
                (vec![agenda::today(&meeting.zone)?], Some(date.to_string()))
            }
        };
        let at = match meeting.at.as_str() {
            "" => USUAL_HOUR.to_owned(),
            at => at.to_owned(),
        };
        // The model it was given stays when the meeting changes.
        let model = match &kept {
            Some(id) => inner.store.routine(id.clone()).await.ok(),
            None => None,
        };
        let model = model.and_then(|routine| routine.plan.rules.model);
        let plan = RoutinePlan {
            id: routine.clone(),
            name: meeting.title.clone(),
            agent_id: meeting.chair.clone(),
            flow_id: None,
            task: meeting.title.clone(),
            on: true,
            when: When::Clock {
                days,
                at,
                month_day: None,
                month: None,
                also: Vec::new(),
            },
            zone: meeting.zone.clone(),
            place: Place::Same,
            rules: Rules {
                until,
                model,
                ..Rules::default()
            },
        };
        let conversation = inner.store.conversation(meeting.conversation_id).await?;
        self.save_routine(conversation.project_id, plan, by).await?;
        // The hour of today may have passed.
        if inner.store.routine(routine.clone()).await?.next.is_none() {
            return self.unset_clock(id, Some(routine)).await;
        }
        Ok(inner.store.bind_meeting(id.clone(), Some(routine)).await?)
    }

    async fn unset_clock(
        &self,
        id: &MeetingId,
        routine: Option<RoutineId>,
    ) -> Result<(), CoreError> {
        if let Some(routine) = routine {
            self.inner.store.bind_meeting(id.clone(), None).await?;
            // The routine of a meeting is its clock, not a thing of its own.
            self.inner.store.remove_routine(routine, None).await?;
            self.inner.tell(Event::Routines);
        }
        Ok(())
    }

    /// Begins the meeting marked, with the person there: it reaches what is theirs.
    ///
    /// # Errors
    ///
    /// Fails when there is no such meeting of the person, or the group is already in one.
    pub async fn start_meeting(
        &self,
        id: MeetingId,
        by_voice: bool,
        by: PersonId,
    ) -> Result<(), CoreError> {
        let mut meeting = self.meeting_of(&id, &by).await?;
        meeting.person_id = by;
        self.inner.begin_meeting(&meeting, false, by_voice).await
    }

    /// The meeting a call of a group is: the one going on, or else the one marked, which `by`
    /// begins by calling.
    pub(crate) async fn meeting_to_call(
        &self,
        conversation_id: &ConversationId,
        by: &PersonId,
    ) -> Result<Meeting, CoreError> {
        let meetings = self.inner.store.meetings(conversation_id.clone()).await?;
        let of = |state| meetings.iter().find(|one| one.state == state);
        let mut meeting = of(MeetingState::Going)
            .or_else(|| of(MeetingState::Planned))
            .cloned()
            .ok_or(CoreError::Invalid("there is no meeting to call"))?;
        meeting.person_id = by.clone();
        Ok(meeting)
    }

    /// Gives the floor to the next.
    ///
    /// # Errors
    ///
    /// Fails when there is no such meeting of the person going on.
    pub async fn pass_meeting(&self, id: MeetingId, by: PersonId) -> Result<(), CoreError> {
        let meeting = self.meeting_of(&id, &by).await?;
        self.inner.pass_floor(&meeting).await
    }

    /// Ends it: the record is written first, and asked again it ends at once.
    ///
    /// # Errors
    ///
    /// Fails when there is no such meeting of the person going on.
    pub async fn end_meeting(&self, id: MeetingId, by: PersonId) -> Result<(), CoreError> {
        let meeting = self.meeting_of(&id, &by).await?;
        let stopped = self.inner.store.wrap_up_meeting(id, now()).await?;
        self.inner.moved(&meeting.conversation_id, stopped).await;
        Ok(())
    }

    /// Turns the switch of a task of the record.
    ///
    /// # Errors
    ///
    /// Fails when there is no such task of a meeting of the person.
    pub async fn keep_meeting_task(
        &self,
        id: MeetingId,
        point: String,
        kept: bool,
        by: PersonId,
    ) -> Result<(), CoreError> {
        let meeting = self.meeting_of(&id, &by).await?;
        self.inner.store.keep_point(id, point, kept).await?;
        self.inner.tell_meetings(&meeting.conversation_id).await;
        Ok(())
    }

    /// Puts on the board the tasks switched on, each once.
    ///
    /// # Errors
    ///
    /// Fails when there is no such meeting of the person, or they could not be written.
    pub async fn confirm_meeting(&self, id: MeetingId, by: PersonId) -> Result<(), CoreError> {
        let meeting = self.meeting_of(&id, &by).await?;
        if !meeting.to_board {
            return Err(CoreError::Invalid(
                "the tasks of this meeting stay off the board",
            ));
        }
        let inner = &self.inner;
        let tasks = inner.store.confirm_tasks(id).await?;
        if tasks.is_empty() {
            return Ok(());
        }
        let points: Vec<String> = tasks.iter().map(|task| task.id.clone()).collect();
        let conversation_id = meeting.conversation_id;
        if let Err(error) = inner.to_board(conversation_id.clone(), tasks, by).await {
            inner.store.unconfirm_tasks(points).await?;
            return Err(error);
        }
        inner.tell_meetings(&conversation_id).await;
        Ok(())
    }

    /// A meeting the person sees.
    async fn meeting_of(&self, id: &MeetingId, by: &PersonId) -> Result<Meeting, CoreError> {
        let meeting = self.inner.store.meeting(id.clone()).await?;
        self.reach(by, &meeting.conversation_id).await?;
        Ok(meeting)
    }
}

impl Inner {
    /// Writes the tasks confirmed on the board, as the person, each with the id of its point.
    async fn to_board(
        &self,
        conversation_id: ConversationId,
        tasks: Vec<Confirmed>,
        by: PersonId,
    ) -> Result<(), CoreError> {
        let mut writing = self.writing_of(by).await?;
        writing.conversation_id = Some(conversation_id);
        let mut inputs = Vec::with_capacity(tasks.len());
        for task in tasks {
            let id = task.id.parse();
            inputs.push(ItemInput {
                id: Some(id.map_err(|_| CoreError::Invalid("there is no such task"))?),
                // It is new, under the id of its point.
                version: Some(0),
                kind: Some("task".to_owned()),
                title: Some(task.text),
                date: task.due,
                agent: task.agent,
                ..ItemInput::default()
            });
        }
        self.put_items(writing, inputs).await?;
        Ok(())
    }

    pub(crate) async fn tell_meetings(&self, conversation_id: &ConversationId) {
        match self.store.meetings(conversation_id.clone()).await {
            Ok(meetings) => self.tell(Event::Meetings {
                conversation_id: conversation_id.clone(),
                meetings,
            }),
            Err(error) => log("could not read the meetings of a conversation", &error),
        }
    }

    /// Stops the answers a meeting no longer waits for, and goes on with what it put in line.
    async fn moved(self: &Arc<Self>, conversation_id: &ConversationId, stopped: Vec<TurnId>) {
        for turn in stopped {
            self.signals(turn).await.stop.cancel();
        }
        self.wake.notify_one();
        self.tell_meetings(conversation_id).await;
        self.tell_activities(conversation_id, None).await;
    }

    /// Begins by voice the meeting of a group, or takes it up again, or leaves it to go on in
    /// writing.
    pub(crate) async fn voice_meeting(
        self: &Arc<Self>,
        meeting: &Meeting,
        heard: bool,
    ) -> Result<(), CoreError> {
        if heard && meeting.state == MeetingState::Planned {
            return self.begin_meeting(meeting, false, true).await;
        }
        let conversation_id = meeting.conversation_id.clone();
        self.store
            .hear_meeting(conversation_id, heard, now())
            .await?;
        self.moved(&meeting.conversation_id, Vec::new()).await;
        Ok(())
    }

    /// Gives the floor of a meeting to the next, whoever asked.
    pub(crate) async fn pass_floor(self: &Arc<Self>, meeting: &Meeting) -> Result<(), CoreError> {
        let stopped = self.store.pass_meeting(meeting.id.clone(), now()).await?;
        self.moved(&meeting.conversation_id, stopped).await;
        Ok(())
    }

    /// Holds the next speaker while the one before is still heard.
    pub(crate) async fn hold_meeting(
        self: &Arc<Self>,
        conversation_id: &ConversationId,
        held: bool,
    ) -> Result<(), CoreError> {
        self.store
            .hold_meeting(conversation_id.clone(), held, now())
            .await?;
        self.moved(conversation_id, Vec::new()).await;
        Ok(())
    }

    async fn begin_meeting(
        self: &Arc<Self>,
        meeting: &Meeting,
        alone: bool,
        by_voice: bool,
    ) -> Result<(), CoreError> {
        let language = self.language_of(meeting.person_id.clone()).await?;
        let starting = MeetingStart {
            id: meeting.id.clone(),
            person: meeting.person_id.clone(),
            at: now(),
            alone,
            by_voice,
            next: (MeetingId::random(), agenda::recap_title(language)),
        };
        let stopped = self.store.start_meeting(starting).await?;
        // One of today only is not begun again by the clock.
        if meeting.every == Every::Once
            && let Some(routine) = self.store.routine_of_meeting(meeting.id.clone()).await?
        {
            self.store.bind_meeting(meeting.id.clone(), None).await?;
            self.store.remove_routine(routine, None).await?;
            self.tell(Event::Routines);
        }
        self.moved(&meeting.conversation_id, stopped).await;
        Ok(())
    }

    /// Begins the meeting of a routine whose time came, or that the person ran, and keeps when
    /// it comes again. `false` for a routine of no meeting.
    pub(crate) async fn meet_by_routine(
        self: &Arc<Self>,
        id: &RoutineId,
        alone: bool,
        next: Option<Option<i64>>,
    ) -> Result<bool, CoreError> {
        let Some(marked) = self.store.meeting_of_routine(id.clone()).await? else {
            return Ok(false);
        };
        if let Some(next) = next {
            self.store.set_next_run(id.clone(), next).await?;
        }
        if let Some(marked) = marked {
            let meeting = self.store.meeting(marked).await?;
            match self.begin_meeting(&meeting, alone, false).await {
                // The one before is still going on: this time goes by.
                Ok(()) | Err(CoreError::Store(anarchy_store::StoreError::Refused(_))) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(true)
    }

    /// What the person wrote reaches the meeting going on: who they named is heard first.
    pub(crate) async fn said_in_meeting(
        &self,
        (meeting, seated): (MeetingId, Vec<AgentId>),
        conversation_id: &ConversationId,
        text: &str,
    ) -> Result<(), CoreError> {
        let agents = self.store.agents().await?;
        let seated = agents.iter().filter(|agent| seated.contains(&agent.id));
        let named = crate::mention::named(text, seated);
        self.store.meeting_heard(meeting, named, now()).await?;
        self.wake.notify_one();
        self.tell_meetings(conversation_id).await;
        Ok(())
    }

    /// Tells how a meeting stands after one of its turns. Returns what is worth a notice: a
    /// meeting that ended without the person and left something only they can settle.
    pub(crate) async fn after_meeting_turn(
        self: &Arc<Self>,
        turn: &StartedTurn,
    ) -> Option<Happened> {
        let meeting = turn.meeting.as_ref()?;
        if meeting.part == MeetingPart::Prepare {
            // What was prepared is notes, and no message stays.
            self.take_away(&turn.conversation_id, vec![turn.answer.id.clone()])
                .await;
        }
        self.tell_meetings(&turn.conversation_id).await;
        match self.needed(turn).await {
            Ok(needed) => needed,
            Err(error) => {
                log("could not read what a meeting left", &error);
                None
            }
        }
    }

    async fn needed(&self, turn: &StartedTurn) -> Result<Option<Happened>, CoreError> {
        let Some((id, ..)) = self.store.meeting_turn(turn.id).await? else {
            return Ok(None);
        };
        let meeting = self.store.meeting(id.clone()).await?;
        let needs = match meeting.alone && meeting.state == MeetingState::Ended {
            true => self.store.meeting_needs(id).await?,
            false => Vec::new(),
        };
        Ok((!needs.is_empty()).then(|| Happened::Ended {
            conversation_id: turn.conversation_id.clone(),
            agent_id: turn.agent.id.clone(),
            failed: false,
            routine: true,
            text: needs.join("\n"),
            made: Vec::new(),
        }))
    }
}
