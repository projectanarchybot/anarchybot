//! The whiteboard: a text file with one piece on each line, changed piece by piece, so that
//! people and bots who draw at the same moment all stay; of one piece changed by two, the later
//! one stays. Who has it open is told what changed since they last asked, and where the others
//! are.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use anarchy_store::{AgentId, AttachmentKind, FileId, May, MessageId, PersonId, Sight};
use serde::{Deserialize, Serialize};

use super::{Hand, INDEXED, LONGEST_TEXT, Opened, read_text, unreadable};
use crate::{Core, CoreError, Event, now};

/// The ending of the files that are boards.
pub(crate) const ENDING: &str = ".board";
/// The most pieces of one board.
const MOST_PIECES: usize = 5_000;
/// The words of one note, and the numbers of one drawing.
const LONGEST_WORDS: usize = 1_000;
const MOST_POINTS: usize = 4_000;
/// How far from the start a piece may be, and how big.
const FARTHEST: i32 = 1_000_000;
const BIGGEST: i32 = 10_000;
/// Changes of which the pieces are remembered, to send only those.
const REMEMBERED: usize = 500;
/// How long someone is shown where they were last seen.
const SEEN_FOR: Duration = Duration::from_secs(8);
/// One stretch of work by one hand, listed once in the history of the file.
const STRETCH_MS: i64 = 10 * 60_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BoardPieceKind {
    Note,
    Box,
    Line,
    Draw,
    Picture,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BoardTone {
    #[default]
    Amber,
    Pink,
    Blue,
    Green,
    Violet,
    Orange,
    Plain,
}

fn is_zero(one: &i32) -> bool {
    *one == 0
}

/// One thing on a board.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardPiece {
    pub id: String,
    pub kind: BoardPieceKind,
    pub x: i32,
    pub y: i32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub w: i32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub h: i32,
    #[serde(default)]
    pub tone: BoardTone,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// Pairs of places counted from `x` and `y`: of a line or of a drawing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<i32>,
    /// A file of the server, and never an address outside.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<FileId>,
}

/// Where the picture of a piece is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardPicture {
    pub id: FileId,
    pub in_conversation: bool,
}

/// Someone else who has the board open and where their pointer is, or a bot that just drew.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Present {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub person: Option<PersonId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<AgentId>,
    pub x: i32,
    pub y: i32,
}

/// A board as it is now, or what of it changed since a version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardView {
    pub id: FileId,
    pub name: String,
    pub version: u64,
    /// `pieces` is all of the board, and whatever is not in it is gone.
    pub full: bool,
    pub pieces: Vec<BoardPiece>,
    pub removed: Vec<String>,
    pub here: Vec<Present>,
    pub writable: bool,
    /// The pictures of `pieces` that whoever asks may see.
    pub pictures: Vec<BoardPicture>,
}

/// What is kept of an open board while the server runs.
#[derive(Debug)]
struct Live {
    version: u64,
    /// The pieces of each of the latest changes, by the version they made.
    log: VecDeque<(u64, Vec<String>)>,
    here: HashMap<PersonId, (i32, i32, Instant)>,
    drawing: HashMap<AgentId, (i32, i32, Instant)>,
}

impl Live {
    fn new() -> Self {
        Self {
            // A version of an earlier run of the server is older than any of this one.
            version: u64::try_from(now()).unwrap_or_default(),
            log: VecDeque::new(),
            here: HashMap::new(),
            drawing: HashMap::new(),
        }
    }

    /// Who else was seen on the board lately.
    fn others(&mut self, person: &PersonId) -> Vec<Present> {
        self.here.retain(|_, (_, _, at)| at.elapsed() < SEEN_FOR);
        self.drawing.retain(|_, (_, _, at)| at.elapsed() < SEEN_FOR);
        let people = self.here.iter().filter(|(other, _)| *other != person);
        let people = people.map(|(other, (x, y, _))| Present {
            person: Some(other.clone()),
            agent: None,
            x: *x,
            y: *y,
        });
        let bots = self.drawing.iter().map(|(bot, (x, y, _))| Present {
            person: None,
            agent: Some(bot.clone()),
            x: *x,
            y: *y,
        });
        people.chain(bots).collect()
    }

    /// The pieces changed after `since`; `None` when it is not remembered that far.
    fn changed_since(&self, since: u64) -> Option<HashSet<&str>> {
        if since == self.version {
            return Some(HashSet::new());
        }
        let first = self.log.front()?.0;
        if since + 1 < first || since > self.version {
            return None;
        }
        Some(
            self.log
                .iter()
                .filter(|(version, _)| *version > since)
                .flat_map(|(_, ids)| ids.iter().map(String::as_str))
                .collect(),
        )
    }

    fn changed(&mut self, ids: Vec<String>) {
        self.version += 1;
        self.log.push_back((self.version, ids));
        if self.log.len() > REMEMBERED {
            self.log.pop_front();
        }
    }
}

/// The boards somebody opened.
#[derive(Debug, Default)]
pub(crate) struct Boards(Mutex<HashMap<FileId, Live>>);

impl Boards {
    fn with<T>(&self, id: &FileId, act: impl FnOnce(&mut Live) -> T) -> T {
        let mut boards = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        act(boards.entry(id.clone()).or_insert_with(Live::new))
    }
}

/// The pieces a text says, a line each. A line that is none is passed over.
pub(super) fn parse(text: &str) -> Vec<BoardPiece> {
    text.lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

pub(super) fn written(pieces: &[BoardPiece]) -> Result<String, CoreError> {
    let mut text = String::new();
    for piece in pieces {
        text.push_str(&serde_json::to_string(piece).map_err(|_| unreadable())?);
        text.push('\n');
    }
    Ok(text)
}

/// The board with `put` in place of the pieces of their ids, or added, and without `removed`.
pub(super) fn applied(
    mut pieces: Vec<BoardPiece>,
    put: Vec<BoardPiece>,
    removed: &[String],
) -> Vec<BoardPiece> {
    let mut at: HashMap<String, usize> = pieces
        .iter()
        .enumerate()
        .map(|(index, piece)| (piece.id.clone(), index))
        .collect();
    for piece in put {
        match at.get(&piece.id) {
            Some(&index) => pieces[index] = piece,
            None => {
                at.insert(piece.id.clone(), pieces.len());
                pieces.push(piece);
            }
        }
    }
    if !removed.is_empty() {
        let gone: HashSet<&str> = removed.iter().map(String::as_str).collect();
        pieces.retain(|piece| !gone.contains(piece.id.as_str()));
    }
    pieces
}

/// What a bot says of a piece: a new one, or what changes in one that is there.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct Sketch {
    id: Option<String>,
    kind: Option<BoardPieceKind>,
    x: Option<i32>,
    y: Option<i32>,
    w: Option<i32>,
    h: Option<i32>,
    tone: Option<BoardTone>,
    text: Option<String>,
    points: Option<Vec<i32>>,
}

/// The pieces these sketches make on a board that has `pieces`. A new one with no place goes
/// below what is there.
fn sketched(pieces: &[BoardPiece], sketches: Vec<Sketch>) -> Vec<BoardPiece> {
    let there: HashMap<&str, &BoardPiece> = pieces
        .iter()
        .map(|piece| (piece.id.as_str(), piece))
        .collect();
    let lowest = pieces.iter().map(|piece| piece.y.saturating_add(piece.h));
    let top = lowest.max().map_or(0, |y| y.saturating_add(16));
    let mut placed = 0;
    let mut whole = |sketch: Sketch| {
        let id = sketch.id.unwrap_or_else(|| MessageId::random().to_string());
        let mut piece = there.get(id.as_str()).map_or_else(
            || {
                let kind = sketch.kind.unwrap_or(BoardPieceKind::Note);
                let (w, h) = match kind {
                    BoardPieceKind::Note => (116, 84),
                    BoardPieceKind::Box => (160, 100),
                    _ => (0, 0),
                };
                let points = match kind {
                    BoardPieceKind::Line => vec![0, 0, 120, 0],
                    _ => Vec::new(),
                };
                let (x, y) = if sketch.x.is_none() || sketch.y.is_none() {
                    placed += 1;
                    place_of(placed - 1, top)
                } else {
                    (0, 0)
                };
                BoardPiece {
                    id: id.clone(),
                    kind,
                    x,
                    y,
                    w,
                    h,
                    tone: BoardTone::default(),
                    text: String::new(),
                    points,
                    picture: None,
                }
            },
            |piece| (*piece).clone(),
        );
        piece.kind = sketch.kind.unwrap_or(piece.kind);
        piece.x = sketch.x.unwrap_or(piece.x);
        piece.y = sketch.y.unwrap_or(piece.y);
        piece.w = sketch.w.unwrap_or(piece.w);
        piece.h = sketch.h.unwrap_or(piece.h);
        piece.tone = sketch.tone.unwrap_or(piece.tone);
        piece.text = sketch.text.unwrap_or(piece.text);
        piece.points = sketch.points.unwrap_or(piece.points);
        piece
    };
    sketches.into_iter().map(&mut whole).collect()
}

/// Where the note number `at` of a run of notes goes, in rows of four from `top` down.
fn place_of(at: usize, top: i32) -> (i32, i32) {
    const ACROSS: usize = 4;
    let step = |along: usize, step: i32| i32::try_from(along).unwrap_or(0).saturating_mul(step);
    let x = step(at % ACROSS, 132) + 24;
    let y = step(at / ACROSS, 100)
        .saturating_add(top)
        .saturating_add(24);
    (x, y)
}

/// Refuses a piece no board holds.
fn check(piece: &BoardPiece) -> Result<(), CoreError> {
    let named = (1..=40).contains(&piece.id.len())
        && piece
            .id
            .bytes()
            .all(|one| one.is_ascii_alphanumeric() || one == b'-' || one == b'_');
    let near = |one: i32| (-FARTHEST..=FARTHEST).contains(&one);
    let sized = |one: i32| (0..=BIGGEST).contains(&one);
    let drawn = piece.points.len() <= MOST_POINTS
        && piece.points.len().is_multiple_of(2)
        && piece.points.iter().copied().all(near);
    let pictured = (piece.kind == BoardPieceKind::Picture) == piece.picture.is_some();
    if named
        && near(piece.x)
        && near(piece.y)
        && sized(piece.w)
        && sized(piece.h)
        && piece.text.chars().count() <= LONGEST_WORDS
        && drawn
        && pictured
    {
        Ok(())
    } else {
        Err(CoreError::Invalid("a piece of the board cannot be kept"))
    }
}

/// The text of a new board with a note for each of these, in rows of four.
pub(crate) fn of_notes(words: &[String]) -> Result<String, CoreError> {
    const TONES: [BoardTone; 4] = [
        BoardTone::Amber,
        BoardTone::Pink,
        BoardTone::Blue,
        BoardTone::Green,
    ];
    if words.len() > MOST_PIECES {
        return Err(CoreError::Invalid(
            "there is no room for more on this board",
        ));
    }
    let pieces: Vec<BoardPiece> = words
        .iter()
        .enumerate()
        .map(|(at, text)| {
            let (x, y) = place_of(at, 0);
            BoardPiece {
                id: format!("n{at}"),
                kind: BoardPieceKind::Note,
                x,
                y,
                w: 116,
                h: 84,
                tone: TONES[at % TONES.len()],
                text: text.chars().take(LONGEST_WORDS).collect(),
                points: Vec::new(),
                picture: None,
            }
        })
        .collect();
    written(&pieces)
}

/// Whether a file called so is a board.
pub(crate) fn is_named(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(ENDING)
}

fn is_board(opened: &Opened) -> Result<(), CoreError> {
    if is_named(&opened.kept.name) {
        Ok(())
    } else {
        Err(CoreError::Invalid("this file is not a board"))
    }
}

impl Core {
    /// A board, or what of it changed since the version `since`. `at` is where the pointer of
    /// whoever asks is, which the others are told.
    ///
    /// # Errors
    ///
    /// Fails when there is no such board for that person.
    pub async fn board(
        &self,
        person: PersonId,
        sight: Sight,
        id: FileId,
        since: Option<u64>,
        at: Option<(i32, i32)>,
    ) -> Result<BoardView, CoreError> {
        let opened = self
            .file_of(&person, sight.clone(), id.clone(), None)
            .await?;
        is_board(&opened)?;
        // The version is read before the file: what changes in between comes again next time.
        let (version, changed, here) = self.inner.boards.with(&id, |live| {
            if let Some((x, y)) = at {
                live.here.insert(person.clone(), (x, y, Instant::now()));
            }
            let here = live.others(&person);
            let changed = since.and_then(|since| {
                let ids = live.changed_since(since)?;
                Some(ids.into_iter().map(str::to_owned).collect::<HashSet<_>>())
            });
            (live.version, changed, here)
        });
        let full = changed.is_none();
        let (pieces, removed) = match changed {
            Some(ids) if ids.is_empty() => (Vec::new(), Vec::new()),
            changed => {
                let mut pieces = parse(&read_text(&opened).await?);
                let mut removed = Vec::new();
                if let Some(mut ids) = changed {
                    pieces.retain(|piece| ids.remove(&piece.id));
                    removed = ids.into_iter().collect();
                }
                (pieces, removed)
            }
        };
        let pictures = self.pictures_of(&person, sight, &pieces).await;
        Ok(BoardView {
            id,
            name: opened.kept.name,
            version,
            full,
            pieces,
            removed,
            here,
            writable: opened.may == May::Change,
            pictures,
        })
    }

    /// Draws on a board what a bot sketched, and takes pieces off it.
    ///
    /// # Errors
    ///
    /// As [`Core::change_board`].
    pub(super) async fn sketch_board(
        &self,
        hand: Hand,
        sight: Sight,
        id: FileId,
        sketches: Vec<Sketch>,
        removed: Vec<String>,
    ) -> Result<(), CoreError> {
        let person = hand.person.clone();
        let board = self
            .board(person, sight.clone(), id.clone(), None, None)
            .await?;
        let put = sketched(&board.pieces, sketches);
        self.change_board(hand, sight, id, put, removed).await
    }

    /// Where the pictures of these pieces are, of those the person may see.
    async fn pictures_of(
        &self,
        person: &PersonId,
        sight: Sight,
        pieces: &[BoardPiece],
    ) -> Vec<BoardPicture> {
        let mut pictures = Vec::new();
        for id in pieces.iter().filter_map(|piece| piece.picture.clone()) {
            // One the person may not see is shown as such by the screen.
            if let Ok(found) = self.file_of(person, sight.clone(), id.clone(), None).await {
                pictures.push(BoardPicture {
                    id,
                    in_conversation: found.kept.conversation_id.is_some(),
                });
            }
        }
        pictures
    }

    /// Puts pieces on a board and takes pieces off it.
    ///
    /// # Errors
    ///
    /// Fails when there is no such board, it may only be read, a piece cannot be kept or there is
    /// no room for it.
    pub async fn change_board(
        &self,
        hand: Hand,
        sight: Sight,
        id: FileId,
        put: Vec<BoardPiece>,
        removed: Vec<String>,
    ) -> Result<(), CoreError> {
        let opened = self
            .file_of(&hand.person, sight.clone(), id.clone(), hand.agent.as_ref())
            .await?;
        is_board(&opened)?;
        opened.writable()?;
        put.iter().try_for_each(check)?;
        for picture in put.iter().filter_map(|piece| piece.picture.clone()) {
            let found = self
                .file_of(&hand.person, sight.clone(), picture, hand.agent.as_ref())
                .await?;
            if found.kept.kind != AttachmentKind::Image {
                return Err(CoreError::Invalid("only a picture goes on a board"));
            }
        }
        if put.is_empty() && removed.is_empty() {
            return Ok(());
        }
        let _order = self.inner.shelf.lock().await;
        let before = read_text(&opened).await?;
        let ids = put
            .iter()
            .map(|piece| piece.id.clone())
            .chain(removed.iter().cloned())
            .collect();
        // Where a bot drew last, for who looks to see it at work.
        let drew = put.last().map(|piece| {
            let right = piece.x.saturating_add(piece.w);
            (right, piece.y.saturating_add(piece.h), Instant::now())
        });
        let pieces = applied(parse(&before), put, &removed);
        if pieces.len() > MOST_PIECES {
            return Err(CoreError::Invalid(
                "there is no room for more on this board",
            ));
        }
        let after = written(&pieces)?;
        if after.len() as u64 > LONGEST_TEXT {
            return Err(CoreError::TooBig);
        }
        self.inner.replace(&opened, after.as_bytes()).await?;
        self.inner.boards.with(&id, |live| {
            live.changed(ids);
            if let (Some(agent), Some(drew)) = (&hand.agent, drew) {
                live.drawing.insert(agent.clone(), drew);
            }
        });
        let words: String = pieces
            .iter()
            .filter(|piece| !piece.text.is_empty())
            .flat_map(|piece| [piece.text.as_str(), "\n"])
            .collect::<String>()
            .chars()
            .take(INDEXED)
            .collect();
        let bytes = i64::try_from(after.len()).map_err(|_| CoreError::TooBig)?;
        let mark = hand.change(id, String::new(), String::new());
        let began = self
            .inner
            .store
            .touch_file(mark, bytes, words, STRETCH_MS, now())
            .await?;
        // The list of files says who works on it, which changes once a stretch.
        if began {
            self.inner.tell(Event::Files);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(id: &str, x: i32) -> BoardPiece {
        BoardPiece {
            id: id.to_owned(),
            kind: BoardPieceKind::Note,
            x,
            y: 0,
            w: 116,
            h: 84,
            tone: BoardTone::Amber,
            text: id.to_owned(),
            points: Vec::new(),
            picture: None,
        }
    }

    /// Two who change different pieces both stay, and of the same piece the later one.
    #[test]
    fn changes_are_joined_piece_by_piece() {
        let board = vec![note("a", 0), note("b", 0)];
        let first = applied(board, vec![note("a", 1)], &[]);
        let second = applied(first, vec![note("b", 2), note("c", 3)], &[]);
        let at: Vec<i32> = second.iter().map(|piece| piece.x).collect();
        assert_eq!(at, [1, 2, 3]);
        let third = applied(second, vec![note("a", 9)], &["b".to_owned()]);
        let at: Vec<i32> = third.iter().map(|piece| piece.x).collect();
        assert_eq!(at, [9, 3]);
    }

    #[test]
    fn a_board_is_read_again_as_written() -> Result<(), CoreError> {
        let mut drawn = note("d", 4);
        drawn.kind = BoardPieceKind::Draw;
        drawn.points = vec![0, 0, 5, 5];
        let board = vec![note("a", 0), drawn];
        let text = written(&board)?;
        assert_eq!(parse(&format!("{text}not a piece\n")), board);
        Ok(())
    }

    #[test]
    fn a_piece_no_board_holds_is_refused() {
        assert!(check(&note("a-1_b", 0)).is_ok());
        assert!(check(&note("", 0)).is_err());
        assert!(check(&note("a/b", 0)).is_err());
        assert!(check(&note("a", FARTHEST + 1)).is_err());
        let mut lost = note("a", 0);
        lost.kind = BoardPieceKind::Picture;
        assert!(check(&lost).is_err());
        let mut odd = note("a", 0);
        odd.points = vec![1];
        assert!(check(&odd).is_err());
    }

    /// What a bot does not say of a piece that is there stays; a new one gets a place below.
    #[test]
    fn a_sketch_changes_only_what_it_says() {
        let moved = Sketch {
            id: Some("a".to_owned()),
            x: Some(9),
            ..Sketch::default()
        };
        let new = Sketch {
            text: Some("bolo".to_owned()),
            ..Sketch::default()
        };
        let pieces = sketched(&[note("a", 0)], vec![moved, new]);
        assert_eq!((pieces[0].x, pieces[0].text.as_str()), (9, "a"));
        assert!(pieces[1].y > 84, "{}", pieces[1].y);
        assert!(check(&pieces[1]).is_ok());
    }

    /// Who asks again is sent what changed since, and all of it when that is forgotten.
    #[test]
    fn only_what_changed_since_is_told() {
        let mut live = Live::new();
        let start = live.version;
        live.changed(vec!["a".to_owned()]);
        live.changed(vec!["b".to_owned()]);
        let since = |since| live.changed_since(since).map(|ids| ids.len());
        assert_eq!(since(start), Some(2));
        assert_eq!(since(start + 1), Some(1));
        assert_eq!(since(start + 2), Some(0));
        assert_eq!(since(start - 1), None);
        assert_eq!(since(start + 9), None);
    }
}
