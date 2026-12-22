//! The bots offered ready on the first use. Their names and jobs are words of the screen, in the
//! person's language: here is only what does not change with it.

use anarchy_store::{Color, Shape};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ReadyBot {
    pub key: &'static str,
    pub shape: Shape,
    pub color: Color,
    /// What it needs of the internet and of a browser for its job.
    #[serde(skip)]
    pub web: bool,
    #[serde(skip)]
    pub browser: bool,
}

const fn bot(key: &'static str, shape: Shape, color: Color, browser: bool) -> ReadyBot {
    ReadyBot {
        key,
        shape,
        color,
        web: true,
        browser,
    }
}

pub const READY_BOTS: [ReadyBot; 5] = [
    bot("agenda", Shape::Arch, Color::Orange, false),
    bot("money", Shape::Clover, Color::Blue, false),
    bot("mail", Shape::Leaf, Color::Green, true),
    bot("home", Shape::Shield, Color::Pink, true),
    bot("research", Shape::Burst, Color::Yellow, true),
];
