//! What came with a message, and how it was made. The server of the e-mail is asked only when
//! one of these is opened, and in pieces; what came is from outside, and nothing of it is run.

use anarchy_store::{FolderId, Item, PersonId, Sight, StoreError};
use anarchy_tools::MailPart;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::Serialize;

use super::{
    Session,
    reading::{Reference, parser},
    refused,
};
use crate::{Core, CoreError, Inner, attachments::shown, prompt::cut_line, shelf::packed_words};

const MOST_FILES: usize = 20;
/// Characters shown of a file that is read.
const MOST_WORDS: usize = 200_000;
const LONGEST_NAME: usize = 300;
/// Of the page a message is, encoded, and of the pictures drawn inside it.
const LARGEST_PAGE: usize = 2 * 1024 * 1024;
const MOST_PICTURES: usize = 10;
/// Endings of what a computer or a phone runs: kept when asked, never opened.
const PROGRAMS: [&str; 30] = [
    "apk", "app", "appimage", "bat", "cmd", "com", "cpl", "deb", "dll", "dmg", "exe", "hta", "iso",
    "jar", "js", "jse", "lnk", "msi", "pkg", "pl", "ps1", "py", "rb", "reg", "rpm", "scr", "sh",
    "so", "vbs", "wsf",
];

/// A file that came with a message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MailFile {
    /// How it is asked for.
    pub part: String,
    pub name: String,
    /// About how much it weighs once opened.
    pub bytes: u64,
    /// A program or a script.
    pub program: bool,
}

fn program(name: &str) -> bool {
    let ending = name.trim_end_matches([' ', '.']).rsplit_once('.');
    ending.is_some_and(|(_, ending)| PROGRAMS.contains(&ending.to_ascii_lowercase().as_str()))
}

/// The pieces that are files of a message, and not its words nor pictures drawn inside them.
fn files(parts: &[MailPart]) -> impl Iterator<Item = &MailPart> {
    parts
        .iter()
        .filter(|part| {
            part.attachment
                || part.named
                || (!part.kind.starts_with("text/") && part.content_id.is_none())
        })
        .take(MOST_FILES)
}

/// The piece that is the page of a message.
fn page(parts: &[MailPart]) -> Option<&MailPart> {
    parts
        .iter()
        .find(|part| part.kind == "text/html" && !part.attachment)
}

/// What asks for the headers of a piece. A message of a single piece has its own.
fn headers_of(section: &str) -> String {
    match section {
        "" => "HEADER".to_owned(),
        section => format!("{section}.MIME"),
    }
}

/// The name a piece has, or one made of its type.
fn name_of(headers: &[u8], kind: &str) -> (String, bool) {
    let parsed = parser().parse_headers(headers);
    let part = parsed.as_ref().map(|message| message.root_part());
    let named = part.and_then(|part| part.attachment_name().map(str::to_owned));
    let encoded = part
        .and_then(|part| part.content_transfer_encoding())
        .is_some_and(|one| one.eq_ignore_ascii_case("base64"));
    let named = named.unwrap_or_else(|| {
        let ending = match kind.split_once('/') {
            Some(("message", _)) => "eml",
            Some((_, sub)) => sub,
            None => "bin",
        };
        format!("file.{ending}")
    });
    (shown(&cut_line(&named, LONGEST_NAME)), encoded)
}

/// Reads one piece whole, as it was before it was encoded to travel.
async fn piece(
    session: &mut Session,
    uid: u32,
    part: &MailPart,
    limit: usize,
) -> Result<Vec<u8>, CoreError> {
    let body = session
        .section(uid, &part.section, limit)
        .await
        .map_err(refused)?;
    // A message inside a message is kept as it is.
    if part.kind == "message/rfc822" {
        return Ok(body);
    }
    // A message of a single piece came with its headers.
    let mut whole = match part.section.as_str() {
        "" => Vec::new(),
        section => {
            let asked = [headers_of(section)];
            let headers = session.sections(uid, &asked, 0, limit).await;
            headers
                .map_err(refused)?
                .into_iter()
                .next()
                .unwrap_or_default()
        }
    };
    whole.extend(body);
    let parsed = parser().parse(&whole).ok_or(StoreError::NotFound("file"))?;
    Ok(parsed.root_part().decoded().into_owned())
}

/// `<img>` of what is not inside the message, said in words in its place. What keeps them from
/// being loaded is the policy of the page; this only says why there is a hole.
fn without_pictures(page: &str, said: &str) -> String {
    let lower = page.to_ascii_lowercase();
    let mut out = String::with_capacity(page.len());
    let mut copied = 0;
    let mut from = 0;
    while let Some(found) = lower[from..].find("<img") {
        let start = from + found;
        from = start + 4;
        if !lower[from..].starts_with(|one: char| one.is_ascii_whitespace() || "/>".contains(one)) {
            continue;
        }
        let mut quote = None;
        let end = lower[from..].bytes().position(|byte| match quote {
            Some(open) => {
                quote = (byte != open).then_some(open);
                false
            }
            None => {
                quote = matches!(byte, b'"' | b'\'').then_some(byte);
                byte == b'>'
            }
        });
        let Some(end) = end.map(|end| from + end + 1) else {
            break;
        };
        let tag = &lower[start..end];
        let inside = ["src=\"data:", "src='data:", "src=data:"];
        if !inside.iter().any(|one| tag.contains(one)) {
            out.push_str(&page[copied..start]);
            out.push_str(
                "<span style=\"display:block;padding:22px 12px;border-radius:12px;\
                 background:#eef0f4;color:#5b616b;font-size:13px;text-align:center\">",
            );
            out.push_str(said);
            out.push_str("</span>");
            copied = end;
        }
        from = end;
    }
    out.push_str(&page[copied..]);
    out
}

/// The files of the message open here, and whether it can be seen as it was made.
pub(super) async fn listed_in(
    session: &mut Session,
    uid: u32,
) -> Result<(Vec<MailFile>, bool), CoreError> {
    let parts = session.structure(uid).await.map_err(refused)?;
    let listed: Vec<_> = files(&parts).collect();
    let mut found = Vec::new();
    if !listed.is_empty() {
        let asked: Vec<_> = listed.iter().map(|one| headers_of(&one.section)).collect();
        let headers = session.sections(uid, &asked, 0, 16 * 1024).await;
        for (part, headers) in listed.into_iter().zip(headers.map_err(refused)?) {
            let (name, encoded) = name_of(&headers, &part.kind);
            found.push(MailFile {
                part: part.section.clone(),
                program: program(&name),
                name,
                // Base64 takes four bytes for three, in lines with two more.
                bytes: match encoded {
                    true => part.size * 57 / 78,
                    false => part.size,
                },
            });
        }
    }
    let original = page(&parts).is_some();
    Ok((found, original))
}

impl Inner {
    async fn pieces_of(
        &self,
        person: PersonId,
        id: &str,
    ) -> Result<(Session, u32, Vec<MailPart>), CoreError> {
        let reference = Reference::parse(id)?;
        let (_, mut session, _) = self.open_at(person, &reference, false).await?;
        let parts = session.structure(reference.uid).await.map_err(refused)?;
        Ok((session, reference.uid, parts))
    }
}

impl Core {
    /// The name and bytes of a file that came with a message.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such message or file, or it is bigger than a file may be.
    pub async fn mail_file(
        &self,
        person: PersonId,
        id: &str,
        part: &str,
    ) -> Result<(String, Vec<u8>), CoreError> {
        let largest = usize::try_from(self.largest_file().await?).unwrap_or(usize::MAX);
        let (mut session, uid, parts) = self.inner.pieces_of(person, id).await?;
        let found = files(&parts).find(|one| one.section == part);
        let found = found.ok_or(StoreError::NotFound("file"))?;
        // Encoded to travel, it is a third bigger.
        let limit = largest.saturating_add(largest / 2);
        if usize::try_from(found.size).unwrap_or(usize::MAX) > limit {
            return Err(CoreError::TooBig);
        }
        let asked = [headers_of(&found.section)];
        let headers = session.sections(uid, &asked, 0, 16 * 1024).await;
        let headers = headers.map_err(refused)?.into_iter().next();
        let (name, _) = name_of(&headers.unwrap_or_default(), &found.kind);
        let bytes = piece(&mut session, uid, found, limit).await?;
        session.done(&self.inner);
        if bytes.len() > largest {
            return Err(CoreError::TooBig);
        }
        Ok((name, bytes))
    }

    /// The words of a text, a sheet or a Word document that came with a message.
    ///
    /// # Errors
    ///
    /// Fails as [`Core::mail_file`] does.
    pub async fn mail_file_words(
        &self,
        person: PersonId,
        id: &str,
        part: &str,
    ) -> Result<String, CoreError> {
        let (name, bytes) = self.mail_file(person, id, part).await?;
        let words = packed_words(&name, &bytes)
            .unwrap_or_else(|| String::from_utf8_lossy(&bytes).into_owned());
        Ok(words.chars().take(MOST_WORDS).collect())
    }

    /// Keeps a file of a message in Arquivos, in a folder of the person when one is named.
    ///
    /// # Errors
    ///
    /// Fails when there is no such file or folder, or it cannot be saved.
    pub async fn keep_mail_file(
        &self,
        person: PersonId,
        sight: Sight,
        id: &str,
        part: &str,
        folder: Option<FolderId>,
    ) -> Result<Item, CoreError> {
        let (name, bytes) = self.mail_file(person.clone(), id, part).await?;
        let mut upload = self.upload_document(&name, person.clone()).await?;
        upload.write(&bytes).await?;
        let item = self.keep_upload(upload).await?;
        if folder.is_some() {
            let file = item.id.as_str().parse();
            let file = file.map_err(|_| StoreError::NotFound("file"))?;
            self.move_file(person, sight, file, folder).await?;
        }
        Ok(item)
    }

    /// A message as it was made, to be shown in a frame where nothing runs. With `pictures`,
    /// those from outside are left for the frame to load; otherwise `said` stands in their place.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such message, or it was not made as a page.
    pub async fn mail_original(
        &self,
        person: PersonId,
        id: &str,
        pictures: bool,
        said: &str,
    ) -> Result<String, CoreError> {
        let (mut session, uid, parts) = self.inner.pieces_of(person, id).await?;
        let found = page(&parts).ok_or(StoreError::NotFound("message"))?;
        let mut whole = match found.section.as_str() {
            "" => Vec::new(),
            section => {
                let asked = [headers_of(section)];
                let headers = session.sections(uid, &asked, 0, LARGEST_PAGE).await;
                headers
                    .map_err(refused)?
                    .into_iter()
                    .next()
                    .unwrap_or_default()
            }
        };
        let body = session.section(uid, &found.section, LARGEST_PAGE).await;
        whole.extend(body.map_err(refused)?);
        let parsed = parser()
            .parse(&whole)
            .ok_or(StoreError::NotFound("message"))?;
        let mut written = parsed
            .body_html(0)
            .ok_or(StoreError::NotFound("message"))?
            .into_owned();
        let mut room = LARGEST_PAGE;
        let drawn = parts.iter().filter(|one| one.kind.starts_with("image/"));
        for part in drawn.take(MOST_PICTURES) {
            let Some(called) = part.content_id.as_ref() else {
                continue;
            };
            let called = format!("cid:{called}");
            let size = usize::try_from(part.size).unwrap_or(usize::MAX);
            if size > room || !written.contains(&called) {
                continue;
            }
            room -= size;
            let bytes = piece(&mut session, uid, part, LARGEST_PAGE).await?;
            let data = format!("data:{};base64,{}", part.kind, STANDARD.encode(bytes));
            written = written.replace(&called, &data);
        }
        session.done(&self.inner);
        if !pictures {
            let said = said
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            written = without_pictures(&written, &said);
        }
        // The first base is the one that counts: nothing in the frame can be followed, since a
        // link would open a window, which the frame may not.
        Ok(format!(
            "<!doctype html><meta charset=\"utf-8\"><base href=\"about:blank\" target=\"_blank\">\
             <style>body{{margin:16px;font:14px/1.5 sans-serif;color:#101214;background:#fff;\
             overflow-wrap:anywhere}}img{{max-width:100%;height:auto}}</style>{written}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_known_by_how_it_ends() {
        for name in ["virus.exe", "a.PDF.js", "run.sh.", "app.apk "] {
            assert!(program(name), "{name}");
        }
        for name in ["conta.pdf", "foto.jpg", "exe", "notas.txt"] {
            assert!(!program(name), "{name}");
        }
    }

    #[test]
    fn pictures_from_outside_give_their_place_to_words() {
        let page = "<p>Oi</p><IMG alt='a>b' src=\"https://example.com/p.gif\"><img src=\"data:image/png;base64,AA\"><imgx>";

        let out = without_pictures(page, "Imagem não carregada");

        assert!(!out.contains("example.com"), "{out}");
        assert!(out.contains("Imagem não carregada</span>"), "{out}");
        assert!(
            out.contains("data:image/png;base64,AA") && out.contains("<imgx>"),
            "{out}"
        );
    }
}
