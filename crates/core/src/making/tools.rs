//! The tool by which a bot makes a file, delivered under its answer.

use std::sync::Arc;

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{
    Attachment, AttachmentId, AttachmentKind, ConversationId, MadeFile, MessageId, PersonId, Site,
    TurnId,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Format, Part, Written, blocks, file_name, written};
use crate::{
    CoreError, Event, Inner,
    reports::{Source, sites},
    toolbox::{asker_of, own_reply, own_use},
};

const MAKE: &str = "file_make";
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
}

impl FileRequest {
    /// `None` for another tool.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[MAKE], tool, input)
    }

    pub(crate) fn about(&self) -> String {
        let Self::Make(making) = self;
        file_name(&making.name, making.format.extension())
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
        let kind = match file.extension {
            "md" | "csv" | "txt" | "slides" | "board" => AttachmentKind::Text,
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
        };
        let conversation = self.conversation_id.clone();
        let preview = file.written.preview;
        let id = attachment
            .id
            .as_str()
            .parse()
            .map_err(|_| crate::shelf::unreadable())?;
        let (name, extension) = (attachment.name.clone(), attachment.extension.clone());
        let content = (content.as_slice(), preview.as_deref());
        self.inner
            .keep_made(conversation, attachment, content, by.clone())
            .await?;
        let store = &self.inner.store;
        let folder = store.place_like(by, id, name, extension).await?;
        if folder.is_some() {
            self.inner.tell(Event::Files);
        }
        Ok(folder)
    }

    pub(crate) async fn run(&self, request: FileRequest) -> ToolReply {
        own_reply(
            self.made(request).await,
            "an agent could not make a file",
            "It could not be made.",
        )
    }

    async fn made(&self, FileRequest::Make(making): FileRequest) -> Result<String, CoreError> {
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

        let input = json!({"name": "a", "format": "pdf", "about": "b", "content": [{"text": "c"}]});
        let request = FileRequest::parse(MAKE, &input)
            .context("another tool")?
            .map_err(anyhow::Error::msg)?;
        assert_eq!(request.about(), "a.pdf");
        Ok(())
    }
}
