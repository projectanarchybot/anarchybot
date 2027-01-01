//! A conversation written out as a Markdown document, a piece at a time, for a person to keep.
//! Only what the screen of who asks shows of it goes: the words, who said them, when, and the
//! names of the files. No step, request or memory.

use std::{collections::HashMap, fmt::Write as _, sync::Arc};

use anarchy_store::{ConversationId, Language, MessageId, PersonId, Written};
use jiff::tz::TimeZone;

use crate::{Core, CoreError, Inner, items::schedule};

pub struct Transcript {
    inner: Arc<Inner>,
    conversation_id: ConversationId,
    reader: PersonId,
    language: Language,
    zone: TimeZone,
    /// The names of the files that came with each message.
    files: HashMap<MessageId, Vec<String>>,
    after: i64,
    /// Only what who asks wrote, without what of others it quotes.
    only_mine: bool,
    /// What goes before the first message, until it went.
    head: String,
    /// What the conversation is called, for the name of the file.
    pub title: String,
}

impl Core {
    /// # Errors
    ///
    /// Fails when there is no such conversation for this person.
    pub async fn transcript(
        &self,
        person: PersonId,
        conversation_id: ConversationId,
    ) -> Result<Transcript, CoreError> {
        self.reach(&person, &conversation_id).await?;
        self.inner.transcript(person, conversation_id, false).await
    }
}

impl Inner {
    /// [`Core::transcript`] for who is already known to have a claim to it.
    pub(crate) async fn transcript(
        self: &Arc<Self>,
        person: PersonId,
        conversation_id: ConversationId,
        only_mine: bool,
    ) -> Result<Transcript, CoreError> {
        let inner = self;
        let conversation = inner.store.conversation(conversation_id.clone()).await?;
        let language = inner.language_of(person.clone()).await?;
        let (zone, _) = inner.zone_of(Some(person.clone())).await?;
        let mut files: HashMap<MessageId, Vec<String>> = HashMap::new();
        for file in inner.store.attachments(conversation_id.clone()).await? {
            let under = file.made.map(|made| made.message).or(file.message_id);
            if let Some(message) = under {
                files.entry(message).or_default().push(file.name);
            }
        }
        let title = match conversation.title.as_str() {
            "" => language
                .pick("Conversa", "Conversación", "Conversation")
                .to_owned(),
            _ => conversation.title,
        };
        Ok(Transcript {
            inner: Arc::clone(inner),
            conversation_id,
            reader: person,
            language,
            zone,
            files,
            after: 0,
            only_mine,
            head: format!("# {title}\n\n"),
            title,
        })
    }
}

impl Transcript {
    /// The next piece of the document, or `None` after the last.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next(&mut self) -> Result<Option<String>, CoreError> {
        let mut piece = std::mem::take(&mut self.head);
        loop {
            let page = self
                .inner
                .store
                .written(
                    self.conversation_id.clone(),
                    self.reader.clone(),
                    self.after,
                )
                .await?;
            let Some(last) = page.last() else {
                return Ok((!piece.is_empty()).then_some(piece));
            };
            self.after = last.seq;
            for message in &page {
                self.write(&mut piece, message);
            }
            // A page of answers that said nothing sends no empty piece.
            if !piece.is_empty() {
                return Ok(Some(piece));
            }
        }
    }

    fn write(&self, into: &mut String, message: &Written) {
        let files = self.files.get(&message.id);
        let another = self.only_mine && !message.mine;
        if another || message.text.trim().is_empty() && files.is_none() {
            return;
        }
        let (you, unnamed, attached, date) = self.language.pick(
            ("Você", "Dono", "Arquivos", "%d/%m/%Y %H:%M"),
            ("Tú", "Dueño", "Archivos", "%d/%m/%Y %H:%M"),
            ("You", "Owner", "Files", "%Y-%m-%d %H:%M"),
        );
        let author = match &message.author {
            _ if message.mine => you,
            Some(author) => author,
            None => unnamed,
        };
        let at = schedule::local(&self.zone, message.at)
            .map(|at| at.strftime(date).to_string())
            .unwrap_or_default();
        // Writing to a string never fails.
        let _ = write!(into, "**{author}**, {at}\n\n");
        for piece in message.quoted.iter().filter(|_| !self.only_mine) {
            let _ = writeln!(into, "> {}\n", piece.replace('\n', "\n> "));
        }
        if !message.text.trim().is_empty() {
            let _ = write!(into, "{}\n\n", message.text.trim_end());
        }
        if let Some(names) = files {
            let _ = write!(into, "{attached}: {}\n\n", names.join(", "));
        }
    }
}
