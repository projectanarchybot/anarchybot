//! The bots offered ready to whoever makes one. Their names and jobs are words of the screen, in the
//! person's language: here is only what does not change with it.

use anarchy_store::{Color, Shape};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ReadyBot {
    pub key: &'static str,
    pub shape: Shape,
    pub color: Color,
    /// What it needs of the internet, a browser and the calendar for its job.
    #[serde(skip)]
    pub web: bool,
    #[serde(skip)]
    pub browser: bool,
    #[serde(skip)]
    pub calendar: bool,
}

const fn bot(key: &'static str, shape: Shape, color: Color) -> ReadyBot {
    ReadyBot {
        key,
        shape,
        color,
        web: true,
        browser: false,
        calendar: false,
    }
}

impl ReadyBot {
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
}

pub const READY_BOTS: [ReadyBot; 10] = [
    bot("agenda", Shape::Arch, Color::Orange).dated(),
    bot("money", Shape::Clover, Color::Blue),
    bot("mail", Shape::Leaf, Color::Green).browsing(),
    bot("home", Shape::Shield, Color::Pink).browsing(),
    bot("research", Shape::Burst, Color::Yellow).browsing(),
    bot("study", Shape::Clover, Color::Violet).dated(),
    bot("language", Shape::Leaf, Color::Yellow),
    bot("trip", Shape::Burst, Color::Blue).browsing().dated(),
    bot("menu", Shape::Arch, Color::Green),
    bot("health", Shape::Shield, Color::Orange).dated(),
];
