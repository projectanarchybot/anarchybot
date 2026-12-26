//! Slides are a text of ours: a line `# title` begins one, `- ` an item of a list, `photo:` names
//! a picture of the same conversation, `notes:` is for who presents, and any other line is said as
//! it is. A bot writes and changes them as it does any text.

use anarchy_store::{AttachmentKind, FileId, PersonId, Sight};
use serde::Serialize;

use super::ApprovalView;
use crate::{Core, CoreError, making};

/// The most slides of one file, and lines of one slide.
const MOST_SLIDES: usize = 200;
const MOST_LINES: usize = 40;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Slide {
    pub title: String,
    pub lines: Vec<SlideLine>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<SlidePicture>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SlideLine {
    pub text: String,
    /// An item of a list.
    pub item: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlidePicture {
    pub name: String,
    /// Absent when there is no such picture for whoever looks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<FileId>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub in_conversation: bool,
}

/// The slides of a file, as they are now or as they will be once approved.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlidesView {
    pub id: FileId,
    pub name: String,
    pub version: i64,
    pub slides: Vec<Slide>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approval: Option<ApprovalView>,
}

/// The slides a text says.
pub(super) fn parse(text: &str) -> Vec<Slide> {
    let mut slides: Vec<Slide> = Vec::new();
    for line in text.lines().map(str::trim_end) {
        if let Some(title) = line.strip_prefix("# ") {
            if slides.len() == MOST_SLIDES {
                break;
            }
            slides.push(Slide {
                title: title.trim().to_owned(),
                ..Slide::default()
            });
            continue;
        }
        if line.trim().is_empty() {
            continue;
        }
        // What comes before the first title is a slide without one.
        if slides.is_empty() {
            slides.push(Slide::default());
        }
        let Some(slide) = slides.last_mut() else {
            continue;
        };
        if let Some(name) = line.strip_prefix("photo:") {
            slide.picture = Some(SlidePicture {
                name: name.trim().to_owned(),
                id: None,
                in_conversation: false,
            });
        } else if let Some(note) = line.strip_prefix("notes:") {
            slide.notes.push(note.trim().to_owned());
        } else if slide.lines.len() < MOST_LINES {
            let (text, item) = match line.trim_start().strip_prefix("- ") {
                Some(item) => (item, true),
                None => (line, false),
            };
            slide.lines.push(SlideLine {
                text: text.trim().to_owned(),
                item,
            });
        }
    }
    slides
}

impl Core {
    /// The slides of a text; `waiting` asks for those that wait to be approved.
    ///
    /// # Errors
    ///
    /// Fails when there is no such file for that person, or it is not a text.
    pub async fn slides(
        &self,
        person: PersonId,
        sight: Sight,
        id: FileId,
        waiting: bool,
    ) -> Result<SlidesView, CoreError> {
        let view = self.file_text(&person, sight.clone(), id.clone()).await?;
        let pending = view
            .approval
            .as_ref()
            .and_then(|approval| approval.pending.as_deref());
        let mut slides = parse(pending.filter(|_| waiting).unwrap_or(&view.text));
        self.find_pictures(&person, sight, &id, &mut slides).await?;
        Ok(SlidesView {
            id,
            name: view.name,
            version: view.version,
            slides,
            approval: view.approval,
        })
    }

    /// The slides as pages of a PDF, and the name to keep it by.
    ///
    /// # Errors
    ///
    /// Fails as [`Core::slides`] does, or when a picture cannot be read.
    pub async fn slides_pdf(
        &self,
        person: PersonId,
        sight: Sight,
        id: FileId,
    ) -> Result<(String, Vec<u8>), CoreError> {
        let view = self
            .slides(person.clone(), sight.clone(), id, false)
            .await?;
        let mut pages = Vec::with_capacity(view.slides.len());
        for slide in view.slides {
            let picture = match slide.picture.as_ref().and_then(|one| one.id.clone()) {
                Some(picture) => Some(self.shelf_bytes(&person, sight.clone(), picture).await?.1),
                None => None,
            };
            pages.push((slide, picture));
        }
        let (name, _) = view.name.rsplit_once('.').unwrap_or((&view.name, ""));
        Ok((format!("{name}.pdf"), making::slides_pdf(&pages)))
    }

    /// Says where each picture named is, among those of the conversation of the slides.
    async fn find_pictures(
        &self,
        person: &PersonId,
        sight: Sight,
        id: &FileId,
        slides: &mut [Slide],
    ) -> Result<(), CoreError> {
        if slides.iter().all(|slide| slide.picture.is_none()) {
            return Ok(());
        }
        let opened = self.file_of(person, sight, id.clone(), None).await?;
        let Some(conversation) = opened.kept.conversation_id else {
            return Ok(());
        };
        let attachments = self.inner.store.attachments(conversation).await?;
        for picture in slides.iter_mut().filter_map(|slide| slide.picture.as_mut()) {
            let found = attachments.iter().rev().find(|one| {
                one.kind == AttachmentKind::Image && one.name.eq_ignore_ascii_case(&picture.name)
            });
            picture.id = found.and_then(|one| one.id.as_str().parse().ok());
            picture.in_conversation = picture.id.is_some();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A title begins a slide, and what is for the presenter or names a picture is not said on it.
    #[test]
    fn titles_begin_slides_and_notes_stay_off_them() {
        let slides = parse(
            "# Recife\nFamília Souza\n\n# Dia 1\n- praia\nphoto: mar.jpg\nnotes: falar do sol\n",
        );
        assert_eq!(slides.len(), 2);
        assert_eq!(slides[0].lines[0].text, "Família Souza");
        assert!(slides[1].lines[0].item && slides[1].lines.len() == 1);
        assert_eq!(slides[1].notes, ["falar do sol"]);
        assert_eq!(
            slides[1].picture.as_ref().map(|one| one.name.as_str()),
            Some("mar.jpg")
        );
        assert_eq!(parse("sem título")[0].title, "");
        assert!(parse("\n\n").is_empty());
    }
}
