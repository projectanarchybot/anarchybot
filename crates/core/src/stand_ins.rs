//! "Estou fora": a person says until when, who answers what their bots ask and whether their
//! routines go on. Who answers may only say yes once or no, and only to what neither pays, takes a
//! password, deletes nor publishes.

use anarchy_store::{Absence, Answer, ApprovalId, PersonId, StandIn};

use crate::{Core, CoreError, Event, Inner, log, notices::Happened, now};

impl Core {
    /// Everything of it that concerns this person.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn away(&self, person: PersonId) -> Result<Absence, CoreError> {
        Ok(self.inner.store.away_of(person, now()).await?)
    }

    /// Says this person is away until then.
    ///
    /// # Errors
    ///
    /// Fails when the time already passed, or who is to answer cannot.
    pub async fn go_away(
        &self,
        person: PersonId,
        until: i64,
        delegate: Option<PersonId>,
        routines: bool,
    ) -> Result<(), CoreError> {
        let stand_in = StandIn {
            person: person.clone(),
            delegate: delegate.clone(),
            accepted: false,
            since: now(),
            until,
            routines,
        };
        self.inner.store.go_away(stand_in).await?;
        if let Some(delegate) = &delegate {
            self.inner.notices.happened(Happened::AskedToStandIn {
                person: delegate.clone(),
                name: self.inner.written_name(&person),
            });
        }
        self.inner.tell_away_changed([Some(person), delegate]);
        Ok(())
    }

    /// Ends it, or once it is over takes away what was told of it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn come_back(&self, person: PersonId) -> Result<(), CoreError> {
        let delegate = self.away(person.clone()).await?.mine;
        self.inner.store.come_back(person.clone(), now()).await?;
        let delegate = delegate.and_then(|mine| mine.delegate);
        self.inner.tell_away_changed([Some(person), delegate]);
        Ok(())
    }

    /// Accepts or refuses to answer for `person`.
    ///
    /// # Errors
    ///
    /// Fails when this was not asked of them, or it is over.
    pub async fn answer_stand_in(
        &self,
        delegate: PersonId,
        person: PersonId,
        accept: bool,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        store
            .answer_stand_in(delegate.clone(), person.clone(), accept, now())
            .await?;
        self.inner.tell_away_changed([Some(person), Some(delegate)]);
        Ok(())
    }

    /// Answers a request in the place of whoever is away: once, or no.
    ///
    /// # Errors
    ///
    /// Fails when it is not theirs to answer.
    pub async fn answer_for(
        &self,
        delegate: PersonId,
        id: ApprovalId,
        allow: bool,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        let person = store.stand_for(delegate.clone(), id.clone(), now()).await?;
        let answer = if allow { Answer::Once } else { Answer::Refuse };
        self.inner
            .settle_request(id, answer, Some(delegate.clone()))
            .await?;
        self.inner.tell_away_changed([Some(person), Some(delegate)]);
        Ok(())
    }
}

impl Inner {
    /// Has the tabs of these people read again how they stand with being away.
    fn tell_away_changed(&self, people: [Option<PersonId>; 2]) {
        for person in people.into_iter().flatten() {
            self.tell(Event::Away { person });
        }
    }

    /// Tells who answers for somebody that one of their requests waits.
    pub(crate) async fn tell_standing(&self, id: &ApprovalId) {
        match self.store.stands_in_for(id.clone(), now()).await {
            Ok(Some((delegate, person))) => {
                self.notices.happened(Happened::StandingFor {
                    person: delegate.clone(),
                    name: self.written_name(&person),
                });
                self.tell(Event::Away { person: delegate });
            }
            Ok(None) => {}
            Err(error) => log("could not tell who answers for another", &error),
        }
    }

    /// The name a person wrote, or nothing: a notice says it better than an id would.
    pub(crate) fn written_name(&self, person: &PersonId) -> String {
        let names = self.people.read();
        let names = names.unwrap_or_else(std::sync::PoisonError::into_inner);
        names
            .iter()
            .find(|one| one.id == *person)
            .map(|one| one.name.clone())
            .unwrap_or_default()
    }
}
