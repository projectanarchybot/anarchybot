//! The tool by which a bot makes a file, delivered under its answer.

use std::sync::Arc;

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{
    Attachment, AttachmentId, AttachmentKind, ConversationId, MadeFile, MessageId, PersonId, Site,
    TurnId,
};
use anarchy_tools::{Address, FetchError, Fetcher};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Format, Part, Written, blocks, file_name, written};
use crate::{
    CoreError, Event, Inner,
    attachments::detect,
    reports::{Source, sites},
    toolbox::{asker_of, own_reply, own_use},
};

const MAKE: &str = "file_make";
const SHOW: &str = "picture_show";
/// What one picture from the web may weigh.
const LARGEST_PICTURE: usize = 5 * 1024 * 1024;
/// More than an answer is read with.
const MOST_PICTURES: usize = 6;
const LONGEST_DETAIL: usize = 200;

pub(crate) fn file_tool() -> OfferedTool {
    OfferedTool::new(
        MAKE,
        "Makes a file and delivers it in the conversation: a letter or résumé (docx, pdf), a \
         sheet (xlsx, csv), plain text (txt, md), slides, or a whiteboard (board). The content \
         is a list of parts, each one of {\"heading\"}, {\"text\"}, {\"list\", \"numbered\"} or \
         {\"table\"}: rows of cells, the first one naming the columns. A cell is a text, a \
         number or {\"formula\": \"SUM(B2:B9)\"}. In slides a heading begins one, and a text line \
         may be \"photo: <picture of this conversation>\" or \"notes: ...\" for who presents. \
         On a board each part is a note.",
        &[
            ("name", text_property("The name of the file")),
            (
                "format",
                json!({"type": "string",
                    "enum": ["docx", "pdf", "xlsx", "csv", "txt", "md", "slides", "board"]}),
            ),
            (
                "about",
                text_property("What is inside, in one line, in the language of the person"),
            ),
            (
                "content",
                json!({"type": "array", "items": {"type": "object"}}),
            ),
            (
                "sources",
                json!({"type": "array", "items": {"type": "object", "properties": {
                    "url": {"type": "string"}, "title": {"type": "string"},
                }}, "description": "Pages it came from"}),
            ),
        ],
        &["name", "format", "about", "content"],
    )
}

/// For a bot that reaches the web.
pub(crate) fn picture_tool() -> OfferedTool {
    OfferedTool::new(
        SHOW,
        "Shows a picture from the web under your answer. The server brings it and keeps it with \
         the files of the conversation, so the person's browser asks nobody. Only PNG, JPEG, GIF \
         or WebP of up to 5 MB.",
        &[
            (
                "url",
                text_property("The address of the picture file itself"),
            ),
            ("page", text_property("The page where you found it")),
            (
                "title",
                text_property("What it shows, in the language of the person"),
            ),
        ],
        &["url", "title"],
    )
}

#[derive(Debug, Deserialize)]
pub(crate) struct Showing {
    url: String,
    page: Option<String>,
    title: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Making {
    name: String,
    format: Format,
    about: String,
    content: Vec<Part>,
    #[serde(default)]
    sources: Vec<Source>,
}

#[derive(Debug, Deserialize)]
pub(crate) enum FileRequest {
    #[serde(rename = "file_make")]
    Make(Making),
    #[serde(rename = "picture_show")]
    Show(Showing),
}

impl FileRequest {
    /// `None` for another tool.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[MAKE, SHOW], tool, input)
    }

    pub(crate) fn about(&self) -> String {
        match self {
            Self::Make(making) => file_name(&making.name, making.format.extension()),
            Self::Show(showing) => crate::prompt::cut_line(&showing.url, LONGEST_DETAIL),
        }
    }

    /// Only a bot that reaches the web is offered what brings from it.
    pub(crate) fn needs_web(&self) -> bool {
        matches!(self, Self::Show(_))
    }
}

/// A file ready to be kept under an answer.
#[derive(Debug)]
pub(crate) struct Delivered {
    pub(crate) name: String,
    pub(crate) extension: &'static str,
    pub(crate) written: Written,
    pub(crate) detail: String,
    pub(crate) sources: Vec<Site>,
}

/// Where the files of one turn go.
#[derive(Debug)]
pub(crate) struct Delivery {
    pub(crate) inner: Arc<Inner>,
    /// Absent in a process started ahead.
    pub(crate) turn: Option<TurnId>,
    pub(crate) conversation_id: ConversationId,
    pub(crate) answer: MessageId,
}

impl Delivery {
    /// Whom what is made is for.
    pub(crate) async fn person(&self) -> Result<PersonId, CoreError> {
        asker_of(&self.inner, self.turn, "nobody is known to have asked").await
    }

    /// Keeps a file under the answer, and with those like it in the folders of the person,
    /// whose name is given.
    pub(crate) async fn keep(
        &self,
        by: PersonId,
        file: Delivered,
    ) -> Result<Option<String>, CoreError> {
        let (id, name, extension) = self.hold(by.clone(), file).await?;
        let store = &self.inner.store;
        let id = id
            .as_str()
            .parse()
            .map_err(|_| crate::shelf::unreadable())?;
        let folder = store.place_like(by, id, name, extension).await?;
        if folder.is_some() {
            self.inner.tell(Event::Files);
        }
        Ok(folder)
    }

    /// Keeps a file under the answer, and nowhere else.
    pub(crate) async fn hold(
        &self,
        by: PersonId,
        file: Delivered,
    ) -> Result<(AttachmentId, String, String), CoreError> {
        let kind = match file.extension {
            "md" | "csv" | "txt" | "slides" | "board" => AttachmentKind::Text,
            "png" | "jpg" | "gif" | "webp" => AttachmentKind::Image,
            _ => AttachmentKind::Other,
        };
        let content = file.written.content;
        let attachment = Attachment {
            id: AttachmentId::random(),
            name: file.name,
            bytes: i64::try_from(content.len()).map_err(|_| CoreError::TooBig)?,
            kind,
            extension: file.extension.to_owned(),
            heard: None,
            said_in: None,
            message_id: None,
            pages: None,
            made: Some(MadeFile {
                message: self.answer.clone(),
                detail: file.detail,
                sources: file.sources,
            }),
            recorded: None,
        };
        let conversation = self.conversation_id.clone();
        let preview = file.written.preview;
        let (name, extension) = (attachment.name.clone(), attachment.extension.clone());
        let kept = attachment.id.clone();
        let content = (content.as_slice(), preview.as_deref());
        self.inner
            .keep_made(conversation, attachment, content, by)
            .await?;
        Ok((kept, name, extension))
    }

    pub(crate) async fn run(&self, request: FileRequest) -> ToolReply {
        own_reply(
            self.made(request).await,
            "an agent could not make a file",
            "It could not be made.",
        )
    }

    async fn made(&self, request: FileRequest) -> Result<String, CoreError> {
        match request {
            FileRequest::Make(making) => self.write(making).await,
            FileRequest::Show(showing) => self.show(showing).await,
        }
    }

    async fn show(&self, showing: Showing) -> Result<String, CoreError> {
        let attachments = self
            .inner
            .store
            .attachments(self.conversation_id.clone())
            .await?;
        let shown = attachments.iter().filter(|one| {
            one.kind == AttachmentKind::Image
                && one
                    .made
                    .as_ref()
                    .is_some_and(|made| made.message == self.answer)
        });
        if shown.count() >= MOST_PICTURES {
            return Err(CoreError::Invalid("that is enough pictures for one answer"));
        }
        let sources = sites(&[Source {
            url: showing.page.unwrap_or_else(|| showing.url.clone()),
            title: showing.title.clone(),
        }])?;
        let (content, extension) = self.inner.picture_of_the_web(&showing.url).await?;
        let name = file_name(&showing.title, extension);
        let file = Delivered {
            name: name.clone(),
            extension,
            written: Written {
                content,
                preview: None,
                left_out: 0,
            },
            detail: crate::prompt::cut_line(&showing.title, LONGEST_DETAIL),
            sources,
        };
        let person = self.person().await?;
        self.keep(person, file).await?;
        Ok(format!(
            "\"{name}\" is under your answer, with where it came from."
        ))
    }

    async fn write(&self, making: Making) -> Result<String, CoreError> {
        let sources = sites(&making.sources)?;
        let extension = making.format.extension();
        let written = written(making.format, &blocks(making.content)?)?;
        if u64::try_from(written.content.len()).unwrap_or(u64::MAX) > crate::LARGEST_FILE {
            return Err(CoreError::TooBig);
        }
        let left_out = written.left_out;
        let name = file_name(&making.name, extension);
        let file = Delivered {
            name: name.clone(),
            extension,
            written,
            detail: crate::prompt::cut_line(&making.about, LONGEST_DETAIL),
            sources,
        };
        let person = self.person().await?;
        let mut said = match self.keep(person, file).await? {
            Some(folder) => format!(
                "\"{name}\" is under your answer, and kept in the folder \"{folder}\". Say in a \
                 line what it is and where it is."
            ),
            None => format!("\"{name}\" is under your answer. Say in a line what it is."),
        };
        if left_out > 0 {
            said.push_str(&format!(
                " {left_out} characters that a PDF here cannot show (emoji, other alphabets) were \
                 left out: tell the person, or make a docx."
            ));
        }
        Ok(said)
    }
}

impl Inner {
    /// Brings a picture by the safe fetch: nothing of the house, after every redirect, and only
    /// what begins as a picture does, whatever the server says it is.
    async fn picture_of_the_web(&self, url: &str) -> Result<(Vec<u8>, &'static str), CoreError> {
        let address = Address::parse(url)
            .map_err(|_| CoreError::Invalid("give the http address of the picture file"))?;
        // The page a test serves on this machine, as a wait for one does.
        let tested = self
            .watched_origin
            .as_deref()
            .is_some_and(|origin| url.starts_with(origin));
        let fetcher = match tested {
            true => Fetcher::new(false).map_err(|_| CoreError::Crypto)?,
            false => self.web.clone(),
        };
        let content = fetcher.at_most(LARGEST_PICTURE).bytes(&address).await;
        let content = content.map_err(|error| {
            CoreError::Invalid(match error {
                FetchError::Forbidden => "that address may not be reached",
                _ => "the picture could not be brought: too large, or the site does not give it",
            })
        })?;
        match detect(&content) {
            (AttachmentKind::Image, extension) => Ok((content, extension)),
            _ => Err(CoreError::Invalid(
                "that is not a picture (PNG, JPEG, GIF or WebP)",
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;
    use crate::toolbox::told_size;

    /// What it adds to each turn that offers it, in characters.
    #[test]
    fn the_tool_stays_small_and_is_understood() -> Result<()> {
        let size = told_size(&[file_tool()]);
        assert!(size < 1_500, "{size}");
        let picture = told_size(&[picture_tool()]);
        assert!(picture < 900, "{picture}");

        let input = json!({"name": "a", "format": "pdf", "about": "b", "content": [{"text": "c"}]});
        let request = FileRequest::parse(MAKE, &input)
            .context("another tool")?
            .map_err(anyhow::Error::msg)?;
        assert_eq!(request.about(), "a.pdf");
        Ok(())
    }
}
