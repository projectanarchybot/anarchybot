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

    const fn later(self) -> Self {
        Self {
            later: true,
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
    bot("study", Shape::Clover, Color::Violet).dated().later(),
    bot("language", Shape::Leaf, Color::Yellow).later(),
    bot("trip", Shape::Burst, Color::Blue)
        .browsing()
        .dated()
        .later(),
    bot("menu", Shape::Arch, Color::Green).later(),
    bot("health", Shape::Shield, Color::Orange).dated().later(),
];
