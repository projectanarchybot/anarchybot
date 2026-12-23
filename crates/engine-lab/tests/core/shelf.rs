//! The app of the files: who reaches what, folders, sheets and texts changed at the side, and the
//! services outside, imitated.

use std::sync::Mutex;

use anarchy_core::{CellSaved, CloudFile, CloudFiles, Content, Hand, PictureMaker, SheetView};
use anarchy_store::{FileId, FileList, FilesAsked, FolderId, PersonId, Sight};

use super::*;

fn me() -> PersonId {
    PersonId::owner()
}

fn mine() -> Sight {
    Some(me())
}

/// A file given to a conversation.
async fn brought(
    team: &Team,
    conversation: &ConversationId,
    name: &str,
    content: &[u8],
) -> Result<FileId> {
    let mut upload = team.core.upload(conversation.clone(), name, me()).await?;
    upload.write(content).await?;
    let attached = team.core.attach(upload).await?;
    Ok(attached.id.as_str().parse()?)
}

async fn a_file(name: &str, content: &[u8]) -> Result<(Team, AgentId, ConversationId, FileId)> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let conversation = converse_and_wait(&team, &nina, "echo ok").await?;
    let id = brought(&team, &conversation, name, content).await?;
    Ok((team, nina, conversation, id))
}

async fn listed(team: &Team, person: PersonId, asked: FilesAsked) -> Result<FileList> {
    let sight = Some(person.clone());
    Ok(team.core.files(person, sight, asked).await?)
}

async fn view(team: &Team, id: &FileId, from: u32) -> Result<SheetView> {
    let hand = Hand::person(me());
    let sheet = team
        .core
        .sheet(&hand, mine(), id.clone(), 0, (from, 20), false)
        .await?;
    Ok(sheet)
}

async fn set(team: &Team, id: &FileId, at: (u32, u32), typed: &str) -> Result<CellSaved> {
    let cells = vec![(at, Content::Typed(typed.to_owned()))];
    let hand = Hand::person(me());
    let saved = team
        .core
        .set_cells(&hand, mine(), id.clone(), 0, cells, None, false)
        .await?;
    Ok(saved)
}

#[tokio::test]
async fn a_sheet_of_100_000_rows_shows_and_changes_only_what_is_asked() -> Result<()> {
    let text: String = (0..100_000).map(|row| format!("{row},{row}\n")).collect();
    let (team, _, _, id) = a_file("grande.csv", text.as_bytes()).await?;

    let end = view(&team, &id, 99_990).await?;
    assert_eq!((end.total, end.rows.len()), (100_000, 10));
    assert_eq!(end.rows[9][0].shown, "99999");

    set(&team, &id, (99_999, 1), "7").await?;
    assert_eq!(view(&team, &id, 99_999).await?.rows[0][1].shown, "7");
    Ok(())
}

#[tokio::test]
async fn formulas_in_a_circle_say_so_and_stay_as_written() -> Result<()> {
    let (team, _, _, id) = a_file("voltas.csv", b"1,2\n").await?;
    set(&team, &id, (0, 0), "=B1").await?;
    set(&team, &id, (0, 1), "=A1").await?;

    let row = view(&team, &id, 0).await?.rows.remove(0);
    assert_eq!(row[0].shown, "#CYCLE");
    assert_eq!(row[0].typed.as_deref(), Some("=B1"));
    Ok(())
}

#[tokio::test]
async fn a_text_saved_over_an_old_version_keeps_both_writings() -> Result<()> {
    let (team, nina, _, id) = a_file("roteiro.md", b"um\ndois\ntres\n").await?;
    let opened = team.core.file_text(&me(), mine(), id.clone()).await?;

    let bot = Hand {
        person: me(),
        agent: Some(nina),
    };
    let base = opened.version;
    team.core
        .save_text(bot, mine(), id.clone(), "um\ndois\nTRES\n", base)
        .await?;
    let joined = team
        .core
        .save_text(
            Hand::person(me()),
            mine(),
            id.clone(),
            "UM\ndois\ntres\n",
            base,
        )
        .await?;

    assert!(joined.merged);
    assert_eq!(joined.text, "UM\ndois\nTRES\n");
    let back = team
        .core
        .restore_text(Hand::person(me()), mine(), id, 0)
        .await?;
    assert_eq!(back.text, "um\ndois\ntres\n");
    Ok(())
}

#[tokio::test]
async fn a_file_removed_in_the_conversation_is_gone_from_who_had_it_open() -> Result<()> {
    let (team, _, conversation, id) = a_file("nota.md", b"oi").await?;
    team.core.file_text(&me(), mine(), id.clone()).await?;

    let attachment = id.to_string().parse()?;
    team.core
        .remove_attachment(conversation, attachment)
        .await?;

    assert!(team.core.file_text(&me(), mine(), id).await.is_err());
    assert_eq!(listed(&team, me(), FilesAsked::default()).await?.total, 0);
    Ok(())
}

#[tokio::test]
async fn folders_hold_files_and_never_themselves() -> Result<()> {
    let (team, _, _, id) = a_file("Passagens.md", b"voo 123").await?;
    let (trip, inside): (FolderId, FolderId) = ("viagem".parse()?, "dentro".parse()?);
    let core = &team.core;
    core.put_file_folder(me(), trip.clone(), "Viagem", None)
        .await?;
    core.put_file_folder(me(), inside.clone(), &"a".repeat(300), Some(trip.clone()))
        .await?;
    let looped = core
        .put_file_folder(me(), trip.clone(), "Viagem", Some(inside))
        .await;
    assert!(looped.is_err());

    core.move_file(me(), mine(), id.clone(), Some(trip.clone()))
        .await?;
    let asked = FilesAsked {
        folder: Some(trip),
        search: None,
    };
    let found = listed(&team, me(), asked).await?;
    assert_eq!(found.files.len(), 1);
    assert!(
        found
            .folders
            .iter()
            .all(|one| one.name.chars().count() < 300)
    );

    let asked = FilesAsked {
        folder: None,
        search: Some("voo".to_owned()),
    };
    assert_eq!(listed(&team, me(), asked).await?.files[0].id, id);
    Ok(())
}

#[tokio::test]
async fn a_name_of_300_letters_is_kept_and_read_again() -> Result<()> {
    let name = format!("{}.md", "n".repeat(300));
    let (team, _, _, id) = a_file(&name, b"longo").await?;
    let opened = team.core.file_text(&me(), mine(), id).await?;
    assert_eq!(opened.text, "longo");
    assert!(opened.name.ends_with(".md"));
    Ok(())
}

#[tokio::test]
async fn the_documents_of_one_person_are_of_nobody_else() -> Result<()> {
    let (team, _) = team_of_one(Engine::Claude, 4).await?;
    let mut upload = team.core.upload_document("exame.txt", me()).await?;
    upload.write(b"colesterol").await?;
    team.core.keep_upload(upload).await?;
    let lia = joined(&team, "Lia").await?;

    let own = listed(&team, me(), FilesAsked::default()).await?;
    assert_eq!(own.files.len(), 1);
    let asked = FilesAsked {
        folder: None,
        search: Some("colesterol".to_owned()),
    };
    assert!(listed(&team, lia.clone(), asked).await?.files.is_empty());
    let opened = team
        .core
        .file_text(&lia, Some(lia.clone()), own.files[0].id.clone())
        .await;
    assert!(opened.is_err());
    Ok(())
}

/// A service that keeps what it is sent, and always has one file.
#[derive(Default)]
struct Drive(Mutex<Vec<(String, Vec<u8>)>>);

impl CloudFiles for Drive {
    async fn list(&self) -> Result<Vec<CloudFile>, CoreError> {
        Ok(vec![CloudFile {
            key: "1".to_owned(),
            name: "contrato.txt".to_owned(),
        }])
    }

    async fn fetch(&self, _: &str) -> Result<Vec<u8>, CoreError> {
        Ok(b"aluguel".to_vec())
    }

    async fn store(&self, name: &str, from: &Path) -> Result<(), CoreError> {
        let content = tokio::fs::read(from).await?;
        if let Ok(mut kept) = self.0.lock() {
            kept.push((name.to_owned(), content));
        }
        Ok(())
    }
}

struct Painter;

impl PictureMaker for Painter {
    async fn make(&self, words: &str) -> Result<Vec<u8>, CoreError> {
        Ok([&b"\x89PNG\r\n\x1a\n"[..], words.as_bytes()].concat())
    }
}

#[tokio::test]
async fn a_service_outside_brings_and_takes_files_and_a_picture_is_kept() -> Result<()> {
    let (team, _) = team_of_one(Engine::Claude, 4).await?;
    let drive = Drive::default();
    let hand = Hand::person(me());
    let found = drive.list().await?;
    let file = found.first().context("the service has a file")?;
    team.core.bring_file(&drive, file, &hand).await?;
    team.core
        .make_picture(&Painter, "convite.png", "um convite", &hand)
        .await?;

    let list = listed(&team, me(), FilesAsked::default()).await?;
    assert_eq!(list.files.len(), 2);
    let brought = list
        .files
        .iter()
        .find(|one| one.name == "contrato.txt")
        .context("what was brought is listed")?;
    team.core
        .send_file(&drive, &hand, mine(), brought.id.clone())
        .await?;
    let kept = drive.0.lock().map(|kept| kept.clone()).unwrap_or_default();
    assert_eq!(kept, [("contrato.txt".to_owned(), b"aluguel".to_vec())]);
    Ok(())
}

#[tokio::test]
async fn a_bot_of_codex_is_shown_a_picture_with_what_it_is_asked() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Codex, 4).await?;
    let conversation = converse_and_wait(&team, &nina, "echo ok").await?;
    brought(&team, &conversation, "foto.png", b"\x89PNG\r\n\x1a\nx").await?;
    send_and_wait(&team, &conversation, &nina, "seen").await?;

    let messages = messages(&team, &conversation).await?;
    let answer = messages.last().context("no answer")?;
    assert_eq!(answer.text, "seen: png");
    Ok(())
}

#[tokio::test]
async fn a_file_of_a_conversation_of_another_person_is_not_listed() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let bia = joined(&team, "Bia").await?;
    let mut events = team.core.watch();
    let id = ConversationId::random();
    let mut asked = request("echo ok");
    asked.by = Some(bia.clone());
    let project = team.project_id.clone();
    team.core
        .create_conversation(id.clone(), project, vec![nina.clone()], asked)
        .await?;
    until_done(&mut events, &id, &nina).await?;
    let mut upload = team.core.upload(id, "segredo.txt", bia.clone()).await?;
    upload.write(b"senha").await?;
    team.core.attach(upload).await?;

    let own = listed(&team, bia, FilesAsked::default()).await?;
    assert_eq!(own.files.len(), 1);
    let others = listed(&team, me(), FilesAsked::default()).await?;
    assert!(others.files.is_empty(), "{others:?}");
    Ok(())
}
