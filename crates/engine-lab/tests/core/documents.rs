//! Documents that have to be approved, where one stopped reading, slides made of our plain text
//! and the whiteboard many draw on at once.

use anarchy_core::{BoardPiece, BoardPieceKind, BoardTone, BoardView, Hand, TextView};
use anarchy_store::{FileId, PersonId};

use super::{
    guests::invited,
    shelf::{a_file, brought, me, mine},
    *,
};

async fn read(team: &Team, person: &PersonId, id: &FileId) -> Result<TextView> {
    let sight = Some(person.clone());
    Ok(team.core.file_text(person, sight, id.clone()).await?)
}

async fn write(team: &Team, person: &PersonId, id: &FileId, text: &str) -> Result<TextView> {
    let base = read(team, person, id).await?.version;
    let hand = Hand::person(person.clone());
    let sight = Some(person.clone());
    Ok(team
        .core
        .save_text(hand, sight, id.clone(), text, base)
        .await?)
}

async fn approve(team: &Team, person: &PersonId, id: &FileId) -> Result<()> {
    let seq = read(team, person, id).await?.version;
    let sight = Some(person.clone());
    team.core
        .approve_file(person.clone(), sight, id.clone(), seq)
        .await?;
    Ok(())
}

/// The version and whether it waits, as `person` is told.
async fn told(team: &Team, person: &PersonId, id: &FileId) -> Result<(u32, bool)> {
    let approval = read(team, person, id).await?.approval;
    let approval = approval.context("nothing to approve")?;
    Ok((approval.version, approval.waits))
}

/// Writing over an approved document must not change what the others read until it is approved.
#[tokio::test]
async fn what_is_written_after_a_yes_waits_and_the_approved_version_stays() -> Result<()> {
    let (team, _, _, id) = a_file("regras.md", b"um\n").await?;
    let lia = joined(&team, "Lia").await?;
    team.core.ask_approval(me(), mine(), id.clone()).await?;
    assert_eq!(told(&team, &me(), &id).await?, (1, false));

    write(&team, &lia, &id, "dois\n").await?;
    let seen = read(&team, &me(), &id).await?;
    let approval = seen.approval.context("nothing to approve")?;
    assert_eq!(seen.text, "um\n");
    assert_eq!(approval.pending.as_deref(), Some("dois\n"));
    assert_eq!(
        (approval.version, approval.waits, approval.mine),
        (2, true, true)
    );
    // Only who was asked says yes.
    let theirs = read(&team, &lia, &id).await?.approval;
    assert!(!theirs.context("nothing to approve")?.mine);
    assert!(approve(&team, &lia, &id).await.is_err());

    approve(&team, &me(), &id).await?;
    let after = read(&team, &lia, &id).await?;
    assert_eq!(after.text, "dois\n");
    assert_eq!(told(&team, &lia, &id).await?, (2, false));
    Ok(())
}

/// A yes is for the version that was read: one written meanwhile is not approved by it.
#[tokio::test]
async fn a_yes_to_a_version_that_changed_meanwhile_is_refused() -> Result<()> {
    let (team, _, _, id) = a_file("regras.md", b"um\n").await?;
    team.core.ask_approval(me(), mine(), id.clone()).await?;
    write(&team, &me(), &id, "dois\n").await?;
    let read_by_then = read(&team, &me(), &id).await?.version;
    write(&team, &me(), &id, "tres\n").await?;

    let late = team
        .core
        .approve_file(me(), mine(), id.clone(), read_by_then)
        .await;
    assert!(late.is_err());
    assert_eq!(read(&team, &me(), &id).await?.text, "um\n");
    Ok(())
}

/// A guest reaches the file of their group and still says yes to nothing.
#[tokio::test]
async fn a_guest_approves_nothing_and_a_stranger_reaches_nothing() -> Result<()> {
    let (team, _, conversation, id) = a_file("regras.md", b"um\n").await?;
    let guest = invited(&team, &conversation).await?;
    team.core.ask_approval(me(), mine(), id.clone()).await?;
    write(&team, &me(), &id, "dois\n").await?;
    assert!(approve(&team, &guest, &id).await.is_err());
    assert_eq!(told(&team, &me(), &id).await?, (2, true));
    Ok(())
}

/// When who approves leaves, the document is not stuck for ever.
#[tokio::test]
async fn whoever_may_change_it_approves_when_the_approver_left() -> Result<()> {
    let (team, _, _, id) = a_file("regras.md", b"um\n").await?;
    let lia = joined(&team, "Lia").await?;
    let rui = joined(&team, "Rui").await?;
    team.core
        .ask_approval(lia.clone(), Some(lia.clone()), id.clone())
        .await?;
    write(&team, &rui, &id, "dois\n").await?;
    assert!(approve(&team, &rui, &id).await.is_err());
    team.core.remove_person(lia).await?;
    approve(&team, &rui, &id).await?;
    assert_eq!(told(&team, &rui, &id).await?, (2, false));
    Ok(())
}

#[tokio::test]
async fn each_person_stops_reading_at_their_own_place() -> Result<()> {
    let (team, _, _, id) = a_file("roteiro.md", b"um\n").await?;
    let lia = joined(&team, "Lia").await?;
    team.core.keep_place(me(), mine(), id.clone(), 0.5).await?;

    assert_eq!(read(&team, &me(), &id).await?.place, Some(0.5));
    assert_eq!(read(&team, &lia, &id).await?.place, None);
    Ok(())
}

fn note(id: &str, x: i32, text: &str) -> BoardPiece {
    BoardPiece {
        id: id.to_owned(),
        kind: BoardPieceKind::Note,
        x,
        y: 0,
        w: 116,
        h: 84,
        tone: BoardTone::Amber,
        text: text.to_owned(),
        points: Vec::new(),
        picture: None,
    }
}

async fn board(
    team: &Team,
    person: &PersonId,
    id: &FileId,
    since: Option<u64>,
) -> Result<BoardView> {
    let sight = Some(person.clone());
    Ok(team
        .core
        .board(person.clone(), sight, id.clone(), since, Some((1, 2)))
        .await?)
}

async fn put(team: &Team, person: &PersonId, id: &FileId, pieces: Vec<BoardPiece>) -> Result<()> {
    let hand = Hand::person(person.clone());
    let sight = Some(person.clone());
    team.core
        .change_board(hand, sight, id.clone(), pieces, Vec::new())
        .await?;
    Ok(())
}

/// What one draws never takes away what another drew meanwhile, and whoever asks again gets
/// only what changed, and where the other is.
#[tokio::test]
async fn two_people_draw_on_one_board_and_both_stay() -> Result<()> {
    let (team, _, _, id) = a_file("festa.board", b"\n").await?;
    let lia = joined(&team, "Lia").await?;
    put(&team, &me(), &id, vec![note("a", 0, "bolo")]).await?;
    let first = board(&team, &lia, &id, None).await?;
    assert!(first.full && first.writable);
    assert_eq!(first.pieces.len(), 1);

    put(&team, &me(), &id, vec![note("a", 50, "bolo")]).await?;
    put(&team, &lia, &id, vec![note("b", 9, "convite")]).await?;
    // Drawing alone does not show a person: whoever has the board open asks for it.
    board(&team, &me(), &id, None).await?;
    let changed = board(&team, &lia, &id, Some(first.version)).await?;
    assert!(!changed.full);
    let at: Vec<(&str, i32)> = changed
        .pieces
        .iter()
        .map(|piece| (piece.id.as_str(), piece.x))
        .collect();
    assert_eq!(at, [("a", 50), ("b", 9)]);
    assert_eq!(changed.here.len(), 1);
    assert_eq!(changed.here[0].person, Some(me()));

    let hand = Hand::person(me());
    team.core
        .change_board(hand, mine(), id.clone(), Vec::new(), vec!["a".to_owned()])
        .await?;
    let gone = board(&team, &lia, &id, Some(changed.version)).await?;
    assert_eq!(gone.removed, ["a"]);
    Ok(())
}

/// What is written piece by piece would go past a yes, so it is not offered one.
#[tokio::test]
async fn a_sheet_and_a_board_are_not_approved() -> Result<()> {
    for name in ["gastos.csv", "festa.board"] {
        let (team, _, _, id) = a_file(name, b"um\n").await?;
        let asked = team.core.ask_approval(me(), mine(), id).await;
        assert!(asked.is_err(), "{name}");
    }
    Ok(())
}

/// A board is never written over as a whole text, which would lose what others drew.
#[tokio::test]
async fn a_board_is_changed_piece_by_piece_only() -> Result<()> {
    let (team, _, _, id) = a_file("festa.board", b"\n").await?;
    put(&team, &me(), &id, vec![note("a", 0, "bolo")]).await?;
    assert!(write(&team, &me(), &id, "outra coisa\n").await.is_err());
    assert_eq!(board(&team, &me(), &id, None).await?.pieces.len(), 1);
    Ok(())
}

/// The pictures of a board are files of the server that the person sees, and only pictures.
#[tokio::test]
async fn only_a_picture_one_sees_goes_on_a_board() -> Result<()> {
    let (team, _, conversation, id) = a_file("festa.board", b"\n").await?;
    let words = brought(&team, &conversation, "nota.txt", b"oi").await?;
    let photo = brought(&team, &conversation, "praia.png", b"\x89PNG\r\n\x1a\n").await?;
    let pictured = |file: FileId| BoardPiece {
        kind: BoardPieceKind::Picture,
        picture: Some(file),
        ..note("p", 0, "")
    };
    assert!(put(&team, &me(), &id, vec![pictured(words)]).await.is_err());
    put(&team, &me(), &id, vec![pictured(photo.clone())]).await?;
    let seen = board(&team, &me(), &id, None).await?;
    assert_eq!(seen.pictures[0].id, photo);
    assert!(seen.pictures[0].in_conversation);
    Ok(())
}

/// What is private to one person is not on the screen of another by its id.
#[tokio::test]
async fn a_board_of_one_person_is_of_nobody_else() -> Result<()> {
    let (team, _) = team_of_one(Engine::Claude, 4).await?;
    let mut upload = team.core.upload_document("meu.board", me()).await?;
    upload.write(b"\n").await?;
    team.core.keep_upload(upload).await?;
    let lia = joined(&team, "Lia").await?;
    let asked = anarchy_store::FilesAsked::default();
    let own = team.core.files(me(), mine(), asked).await?;
    let id = own.files[0].id.clone();

    assert!(board(&team, &lia, &id, None).await.is_err());
    assert!(put(&team, &lia, &id, vec![note("a", 0, "")]).await.is_err());
    assert!(board(&team, &me(), &id, None).await.is_ok());
    Ok(())
}

/// A bot draws by its tool, for who asked, and what it writes on a marked document waits.
#[tokio::test]
async fn a_bot_draws_on_a_board_and_asks_for_the_yes_of_a_person() -> Result<()> {
    let (team, nina, conversation, id) = a_file("festa.board", b"\n").await?;
    let draw = r#"tool board_draw {"name":"festa.board","put":[{"text":"bolo"}]}"#;
    send_and_wait(&team, &conversation, &nina, draw).await?;
    let drawn = board(&team, &me(), &id, None).await?;
    assert_eq!(drawn.pieces[0].text, "bolo");
    // Who looks sees the bot where it drew.
    assert_eq!(drawn.here[0].agent, Some(nina.clone()));

    let rules = brought(&team, &conversation, "regras.md", b"um\n").await?;
    let version = read(&team, &me(), &rules).await?.version;
    let change = format!(
        r#"tool file_change {{"name":"regras.md","text":"dois\n","version":{version},"ask":true}}"#
    );
    send_and_wait(&team, &conversation, &nina, &change).await?;
    assert_eq!(told(&team, &me(), &rules).await?, (2, true));
    assert_eq!(read(&team, &me(), &rules).await?.text, "um\n");
    Ok(())
}

#[tokio::test]
async fn slides_are_read_from_their_text_and_saved_as_a_page_each() -> Result<()> {
    let text = "# Recife\nFamília Souza\n# Dia 1\n- praia\nphoto: praia.png\nnotes: levar boia\n";
    let (team, _, conversation, id) = a_file("recife.slides", text.as_bytes()).await?;
    let photo = brought(&team, &conversation, "praia.png", b"\x89PNG\r\n\x1a\n").await?;

    let view = team.core.slides(me(), mine(), id.clone(), false).await?;
    assert_eq!(view.slides.len(), 2);
    let picture = view.slides[1].picture.clone().context("no picture")?;
    assert_eq!(picture.id, Some(photo));
    let (name, file) = team.core.slides_pdf(me(), mine(), id).await?;
    assert_eq!(name, "recife.pdf");
    assert_eq!(
        String::from_utf8_lossy(&file)
            .matches("/Type/Page/")
            .count(),
        2
    );
    Ok(())
}
