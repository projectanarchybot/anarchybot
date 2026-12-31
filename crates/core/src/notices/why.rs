//! Why a notice came, in one line made from what is written down of the routine behind it and of
//! its rules, never by a model, and the way to hear no more of it.

use anarchy_store::{ConversationId, Language, MessageId, MutedKind, PersonId, Routine, WatchKind};
use serde::Serialize;

use crate::{Core, CoreError, now};

/// Why one answer was brought to the person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WhyNotice {
    pub line: String,
    /// The routine, to name what is turned off.
    pub subject: String,
    /// The person already turned it off.
    pub off: bool,
}

impl Core {
    /// # Errors
    ///
    /// Fails when no routine brought the answer about, or the database cannot be read.
    pub async fn why_notice(
        &self,
        person: PersonId,
        conversation_id: ConversationId,
        message_id: MessageId,
        language: Language,
    ) -> Result<WhyNotice, CoreError> {
        let routine = self.behind(conversation_id, message_id).await?;
        let off = self.inner.store.is_routine_muted(
            person,
            Some(routine.plan.id.clone()),
            None,
            None,
            now(),
        );
        let (line, subject) = reason(&routine, language);
        Ok(WhyNotice {
            line,
            subject,
            off: off.await?,
        })
    }

    /// Turns off what the routine behind an answer tells this person, or back on.
    ///
    /// # Errors
    ///
    /// Fails when no routine brought the answer about, or the database cannot be written.
    pub async fn quiet_notice(
        &self,
        person: PersonId,
        conversation_id: ConversationId,
        message_id: MessageId,
        quiet: bool,
    ) -> Result<(), CoreError> {
        let id = self.behind(conversation_id, message_id).await?.plan.id;
        let _arranging = self.inner.arranging.lock().await;
        let store = &self.inner.store;
        let (kind, id) = (MutedKind::Routine, id.to_string());
        let changed = match quiet {
            true => store.mute_routines(person.clone(), kind, id, None).await?,
            false => store.mute(person.clone(), kind, id, None).await?,
        };
        self.tell_arranged(person, changed).await
    }

    async fn behind(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
    ) -> Result<Routine, CoreError> {
        let store = &self.inner.store;
        let routine = store.routine_behind(conversation_id, Some(message_id));
        let id = routine
            .await?
            .ok_or(CoreError::Invalid("nothing is written of why"))?;
        Ok(store.routine(id).await?)
    }
}

/// The line, and the name of the routine, which is what turning it off is about.
fn reason(routine: &Routine, language: Language) -> (String, String) {
    let name = &routine.plan.name;
    let watch = routine.plan.rules.watch.as_ref();
    // What is watched is written as a sentence begins with it, so the line begins with it.
    let subject = watch.and_then(|watch| watch.subject.as_deref().filter(|one| !one.is_empty()));
    let of = subject.unwrap_or(name);
    let kind = watch.map(|watch| (watch.kind, watch.below.is_some()));
    let line = match kind {
        Some((WatchKind::Price, true)) => language.pick(
            format!("{of}: avisei porque o preço ficou abaixo do que você pediu."),
            format!("{of}: te avisé porque el precio bajó de lo que pediste."),
            format!("{of}: I told you because the price fell below what you asked."),
        ),
        Some((WatchKind::Price, false)) => language.pick(
            format!("{of}: avisei porque o preço mudou."),
            format!("{of}: te avisé porque el precio cambió."),
            format!("{of}: I told you because the price changed."),
        ),
        Some((WatchKind::Page, _)) => language.pick(
            format!("{of}: avisei porque a página mudou."),
            format!("{of}: te avisé porque la página cambió."),
            format!("{of}: I told you because the page changed."),
        ),
        Some((WatchKind::News, _)) => language.pick(
            format!("{of}: avisei porque saiu novidade."),
            format!("{of}: te avisé porque hay novedades."),
            format!("{of}: I told you because there is news."),
        ),
        None if routine.plan.rules.check.is_some() => language.pick(
            format!("Avisei porque aconteceu o que a rotina “{name}” esperava."),
            format!("Te avisé porque pasó lo que la rutina “{name}” esperaba."),
            format!("I told you because what the routine “{name}” waited for happened."),
        ),
        None => language.pick(
            format!("Avisei porque você pediu na rotina “{name}”."),
            format!("Te avisé porque lo pediste en la rutina “{name}”."),
            format!("I told you because you asked for it in the routine “{name}”."),
        ),
    };
    (line, name.clone())
}
