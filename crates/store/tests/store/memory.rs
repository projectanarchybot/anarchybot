//! Pages, their versions, notes and what waits for the person.

use anarchy_store::{
    FactSubject, Learned, MemoryPage, NewNote, Origin, PageDraft, PageId, PersonId, Proposal,
    ProposalAnswer, ProposedPage, Sight, StoreError,
};

use super::*;

fn draft(id: &PageId, title: &str, text: &str, version: u32) -> PageDraft {
    PageDraft {
        id: id.clone(),
        folder: String::new(),
        title: title.to_owned(),
        text: text.to_owned(),
        version,
    }
}

fn owner() -> Sight {
    Some(PersonId::owner())
}

fn wanted(title: &str, text: &str, version: u32) -> ProposedPage {
    ProposedPage {
        folder: None,
        title: title.to_owned(),
        text: text.to_owned(),
        version,
    }
}

impl Fixture {
    fn project(&self) -> ProjectId {
        self.conversation.project_id.clone()
    }

    fn origin(&self) -> Origin {
        Origin {
            agent_id: Some(self.nina.clone()),
            conversation_id: Some(self.conversation.id.clone()),
            person: None,
        }
    }

    async fn save(&self, draft: PageDraft) -> Result<(), StoreError> {
        let origin = Origin::default();
        self.store
            .save_page(self.project(), draft, origin, 10)
            .await
    }

    async fn page(&self, id: &PageId) -> Result<MemoryPage, StoreError> {
        self.store.page(self.project(), id.clone()).await
    }

    async fn propose(&self, page: ProposedPage, now: bool) -> Result<(), StoreError> {
        self.store
            .propose_page(self.project(), self.origin(), page, now, 20)
            .await
    }

    async fn note(&self, text: &str, now: bool) -> Result<(), StoreError> {
        let conversation = self.conversation.id.clone();
        let note = NewNote {
            agent_id: self.nina.clone(),
            owner: Some(PersonId::owner()),
            text: text.to_owned(),
            subject: FactSubject::Other,
            origin: Learned::Guess,
            until: None,
        };
        self.store
            .propose_note(self.project(), conversation, note, now, 20)
            .await
    }

    async fn waiting(&self) -> Result<Vec<Proposal>, StoreError> {
        Ok(self.store.memory(self.project(), owner()).await?.proposals)
    }

    async fn answer_proposal(
        &self,
        proposal: &Proposal,
        keep: bool,
        text: Option<&str>,
    ) -> Result<(), StoreError> {
        let text = text.map(str::to_owned);
        self.store
            .answer_proposal(
                owner(),
                ProposalAnswer {
                    project_id: self.project(),
                    id: proposal.id.clone(),
                    keep,
                    text,
                    everyone: false,
                },
                30,
            )
            .await
    }
}

#[tokio::test]
async fn a_page_changed_by_two_at_once_is_not_overwritten() -> Result<()> {
    let fixture = Fixture::new().await?;
    let id = PageId::random();
    fixture.save(draft(&id, "Pix", "um", 0)).await?;
    fixture.save(draft(&id, "Pix", "dois", 1)).await?;

    let late = fixture.save(draft(&id, "Pix", "tres", 1)).await;
    // The same change sent again, after a lost answer.
    fixture.save(draft(&id, "Pix", "dois", 1)).await?;

    assert!(matches!(late, Err(StoreError::Changed)), "{late:?}");
    let page = fixture.page(&id).await?;
    assert_eq!((page.text.as_str(), page.version), ("dois", 2));
    let taken = fixture.save(draft(&PageId::random(), "PIX", "", 0)).await;
    assert!(matches!(taken, Err(StoreError::Taken)), "{taken:?}");
    Ok(())
}

#[tokio::test]
async fn the_last_fifty_versions_are_kept_and_can_come_back() -> Result<()> {
    let fixture = Fixture::new().await?;
    let id = PageId::random();
    for version in 0..60 {
        let text = format!("texto {version}");
        fixture.save(draft(&id, "Pix", &text, version)).await?;
    }

    let versions = fixture
        .store
        .page_versions(fixture.project(), id.clone())
        .await?;
    assert_eq!(versions.len(), 50);
    assert_eq!((versions[0].version, versions[49].version), (59, 10));

    fixture
        .store
        .restore_page(fixture.project(), id.clone(), 10, 40)
        .await?;
    let page = fixture.page(&id).await?;
    assert_eq!((page.text.as_str(), page.version), ("texto 9", 61));
    Ok(())
}

#[tokio::test]
async fn a_page_tells_who_mentions_it_and_another_project_sees_nothing() -> Result<()> {
    let fixture = Fixture::new().await?;
    let (pix, rules) = (PageId::random(), PageId::random());
    fixture.save(draft(&pix, "Cobrança", "a página", 0)).await?;
    fixture
        .save(draft(&rules, "Regras", "veja [[cobrança]]", 0))
        .await?;

    let page = fixture.page(&pix).await?;
    assert_eq!(page.mentions.len(), 1);
    assert_eq!(page.mentions[0].id, rules);
    let found = fixture
        .store
        .search_pages(fixture.project(), "COBRANCA", Some(PersonId::owner()))
        .await?;
    assert_eq!(found.first().map(|one| &one.id), Some(&pix), "{found:?}");

    let other = Project {
        id: ProjectId::random(),
        name: "outro".to_owned(),
        path: "/projetos/outro".to_owned(),
    };
    fixture.store.add_project(other.clone(), 2).await?;
    let store = &fixture.store;
    assert!(store.page(other.id.clone(), pix.clone()).await.is_err());
    assert!(
        store
            .search_pages(other.id.clone(), "cobranca", Some(PersonId::owner()))
            .await?
            .is_empty()
    );
    let stolen = store
        .save_page(
            other.id.clone(),
            draft(&pix, "Cobrança", "x", 1),
            Origin::default(),
            3,
        )
        .await;
    assert!(matches!(stolen, Err(StoreError::NotFound(_))), "{stolen:?}");

    store
        .remove_page(fixture.project(), pix.clone(), PersonId::owner())
        .await?;
    assert!(fixture.page(&pix).await.is_err());
    assert!(
        store
            .search_pages(fixture.project(), "pagina", Some(PersonId::owner()))
            .await?
            .is_empty()
    );
    Ok(())
}

#[tokio::test]
async fn what_an_agent_proposes_waits_and_never_overwrites_unseen() -> Result<()> {
    let fixture = Fixture::new().await?;
    fixture
        .propose(wanted("Pix", "do agente", 0), false)
        .await?;
    fixture.propose(wanted("pix", "melhor", 0), false).await?;
    let waiting = fixture.waiting().await?;
    assert_eq!(waiting.len(), 1);
    assert!(!waiting[0].stale);

    // The person writes the same page meanwhile.
    let id = PageId::random();
    fixture.save(draft(&id, "Pix", "da pessoa", 0)).await?;
    let waiting = fixture.waiting().await?;
    assert!(waiting[0].stale);
    let unseen = fixture.answer_proposal(&waiting[0], true, None).await;
    assert!(matches!(unseen, Err(StoreError::Changed)), "{unseen:?}");

    fixture
        .answer_proposal(&waiting[0], true, Some("as duas"))
        .await?;
    let page = fixture.page(&id).await?;
    assert_eq!((page.text.as_str(), page.version), ("as duas", 2));
    assert_eq!(page.agent_id.as_ref(), Some(&fixture.nina));
    assert_eq!(
        page.conversation.map(|one| one.id),
        Some(fixture.conversation.id.clone())
    );
    assert!(fixture.waiting().await?.is_empty());

    let old = fixture.propose(wanted("Pix", "velha", 1), false).await;
    assert!(matches!(old, Err(StoreError::Changed)), "{old:?}");
    fixture.propose(wanted("Pix", "agora", 2), true).await?;
    assert_eq!(fixture.page(&id).await?.text, "agora");
    assert!(fixture.waiting().await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn notes_are_kept_searched_and_counted_for_their_agent() -> Result<()> {
    let fixture = Fixture::new().await?;
    fixture.note("A cobrança muda até pagar", false).await?;
    let waiting = fixture.waiting().await?;
    assert_eq!(waiting[0].title, None);
    fixture.answer_proposal(&waiting[0], true, None).await?;
    fixture.answer_proposal(&waiting[0], true, None).await?;
    fixture.note("descartada", false).await?;
    let waiting = fixture.waiting().await?;
    fixture.answer_proposal(&waiting[0], false, None).await?;

    let store = &fixture.store;
    let notes = store
        .search_notes(fixture.nina.clone(), owner(), "cobranca")
        .await?;
    assert_eq!(notes.len(), 1);
    assert!(
        store
            .search_notes(fixture.ivo.clone(), owner(), "cobranca")
            .await?
            .is_empty()
    );
    let overview = store.memory(fixture.project(), owner()).await?;
    assert_eq!(overview.notes.len(), 1);
    assert_eq!(overview.notes[0].count, 1);
    store
        .remove_note(owner(), notes[0].id.clone(), PersonId::owner())
        .await?;
    assert!(store.notes(fixture.nina.clone(), owner()).await?.is_empty());

    for number in 0..20 {
        fixture.note(&format!("nota {number}"), false).await?;
    }
    let full = fixture.note("mais uma", false).await;
    assert!(matches!(full, Err(StoreError::NoRoom(_))), "{full:?}");
    Ok(())
}

#[tokio::test]
async fn a_deleted_conversation_leaves_what_was_kept_from_it() -> Result<()> {
    let fixture = Fixture::new().await?;
    fixture
        .propose(wanted("Pix", "Cobra uma vez.", 0), true)
        .await?;
    let id = fixture
        .store
        .memory(fixture.project(), owner())
        .await?
        .pages[0]
        .id
        .clone();
    assert!(fixture.page(&id).await?.conversation.is_some());

    let conversation = fixture.conversation.id.clone();
    fixture
        .store
        .remove_conversation(conversation, None, 40)
        .await?;

    assert!(fixture.page(&id).await?.conversation.is_none());
    Ok(())
}
