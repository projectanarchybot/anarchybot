//! The bots offered ready on the first use. Their names and jobs are words of the screen, in the
//! person's language: here is only what does not change with it.

use anarchy_store::{Color, Shape};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ReadyBot {
    pub key: &'static str,
    pub shape: Shape,
    pub color: Color,
    /// Offered where a bot is made, not on the first use.
    pub later: bool,
    /// What it needs of the internet, a browser and the calendar for its job.
    #[serde(skip)]
    pub web: bool,
    #[serde(skip)]
    pub browser: bool,
    #[serde(skip)]
    pub calendar: bool,
    /// How it is kept among the ready things, when it is one of them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shelf: Option<Shelf>,
}

/// A bot among the ready things: its face there, and the only things it arrives able to do. What
/// the screen says of it before it is put is read from here, and so is what it is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Shelf {
    pub shape: Shape,
    pub color: Color,
    pub web: bool,
    pub files: bool,
    pub calendar: bool,
    pub mail: bool,
}

/// Writes in the lists of the person, as every bot does, and reaches nothing else.
const fn shelf(shape: Shape, color: Color) -> Shelf {
    Shelf {
        shape,
        color,
        web: false,
        files: false,
        calendar: false,
        mail: false,
    }
}

const fn bot(key: &'static str, shape: Shape, color: Color) -> ReadyBot {
    ReadyBot {
        key,
        shape,
        color,
        later: false,
        web: true,
        browser: false,
        calendar: false,
        shelf: None,
    }
}

impl ReadyBot {
    const fn shelved(self, shelf: Shelf) -> Self {
        Self {
            shelf: Some(shelf),
            ..self
        }
    }

    const fn browsing(self) -> Self {
        Self {
            browser: true,
            ..self
        }
    }

    const fn dated(self) -> Self {
        Self {
            calendar: true,
            ..self
        }
    }

    const fn later(self) -> Self {
        Self {
            later: true,
            ..self
        }
    }
}

pub const READY_BOTS: [ReadyBot; 10] = [
    bot("agenda", Shape::Arch, Color::Orange).dated(),
    bot("money", Shape::Clover, Color::Blue).shelved(Shelf {
        mail: true,
        ..shelf(Shape::Clover, Color::Blue)
    }),
    bot("mail", Shape::Leaf, Color::Green).browsing(),
    bot("home", Shape::Shield, Color::Pink)
        .browsing()
        .shelved(shelf(Shape::Shield, Color::Pink)),
    bot("research", Shape::Burst, Color::Yellow).browsing(),
    bot("study", Shape::Clover, Color::Violet)
        .dated()
        .later()
        .shelved(Shelf {
            files: true,
            ..shelf(Shape::Arch, Color::Orange)
        }),
    bot("language", Shape::Leaf, Color::Yellow).later(),
    bot("trip", Shape::Burst, Color::Blue)
        .browsing()
        .dated()
        .later()
        .shelved(Shelf {
            web: true,
            ..shelf(Shape::Burst, Color::Yellow)
        }),
    bot("menu", Shape::Arch, Color::Green).later(),
    bot("health", Shape::Shield, Color::Orange).dated().later(),
];
