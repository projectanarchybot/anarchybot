//! The teams offered ready. Their names, jobs and the numbers of their panel are words of the
//! screen, in the person's language: here is only what does not change with it.

use anarchy_store::{Color, Shape};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ReadyTeam {
    pub key: &'static str,
    /// The drawing and the colour of the team, on the screen and in its panel.
    pub icon: &'static str,
    pub color: Color,
    /// The first one conducts.
    pub bots: &'static [TeamBot],
    /// The keys of the numbers its panel begins with.
    pub numbers: &'static [&'static str],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TeamBot {
    pub key: &'static str,
    pub shape: Shape,
    pub color: Color,
    /// Whether it comes turned on.
    pub on: bool,
    /// What it needs of the internet, a browser, the calendar and the e-mail for its job.
    #[serde(skip)]
    pub web: bool,
    #[serde(skip)]
    pub browser: bool,
    #[serde(skip)]
    pub calendar: bool,
    #[serde(skip)]
    pub mail: bool,
}

const fn bot(key: &'static str, shape: Shape, color: Color) -> TeamBot {
    TeamBot {
        key,
        shape,
        color,
        on: true,
        web: true,
        browser: false,
        calendar: false,
        mail: false,
    }
}

impl TeamBot {
    const fn off(self) -> Self {
        Self { on: false, ..self }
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

    const fn mailing(self) -> Self {
        Self { mail: true, ..self }
    }
}

/// The one who brings all together, the same in every team.
const LEAD: TeamBot = bot("lead", Shape::Petals, Color::Violet);

pub const READY_TEAMS: [ReadyTeam; 7] = [
    ReadyTeam {
        key: "shop",
        icon: "store",
        color: Color::Orange,
        bots: &[
            LEAD,
            bot("service", Shape::Leaf, Color::Green).mailing(),
            bot("orders", Shape::Shield, Color::Pink),
            bot("money", Shape::Clover, Color::Blue),
            bot("prices", Shape::Burst, Color::Yellow).browsing().off(),
        ],
        numbers: &["sales", "orders", "waiting", "stock"],
    },
    ReadyTeam {
        key: "company",
        icon: "briefcase",
        color: Color::Blue,
        bots: &[
            LEAD,
            bot("sales", Shape::Leaf, Color::Green).mailing(),
            bot("stock", Shape::Shield, Color::Pink),
            bot("buying", Shape::Burst, Color::Yellow).browsing(),
            bot("money", Shape::Clover, Color::Blue),
        ],
        numbers: &["sales", "cash", "stock", "bills"],
    },
    ReadyTeam {
        key: "course",
        icon: "graduationCap",
        color: Color::Violet,
        bots: &[
            LEAD,
            bot("deadlines", Shape::Arch, Color::Orange).dated(),
            bot("works", Shape::Leaf, Color::Green),
            bot("research", Shape::Burst, Color::Yellow).browsing(),
            bot("reading", Shape::Shield, Color::Pink),
        ],
        numbers: &["exam", "works", "reading", "absences"],
    },
    ReadyTeam {
        key: "home",
        icon: "house",
        color: Color::Green,
        bots: &[
            LEAD,
            bot("shopping", Shape::Shield, Color::Pink).browsing(),
            bot("bills", Shape::Clover, Color::Blue).mailing(),
            bot("school", Shape::Arch, Color::Orange).dated(),
        ],
        numbers: &["shopping", "bills", "school", "chores"],
    },
    ReadyTeam {
        key: "event",
        icon: "partyPopper",
        color: Color::Pink,
        bots: &[
            LEAD,
            bot("guests", Shape::Leaf, Color::Green).mailing(),
            bot("spending", Shape::Clover, Color::Blue),
            bot("vendors", Shape::Burst, Color::Yellow).browsing(),
        ],
        numbers: &["days", "guests", "spent", "vendors"],
    },
    ReadyTeam {
        key: "content",
        icon: "clapperboard",
        color: Color::Yellow,
        bots: &[
            LEAD,
            bot("ideas", Shape::Burst, Color::Yellow),
            bot("script", Shape::Leaf, Color::Green),
            bot("publishing", Shape::Arch, Color::Orange).dated(),
        ],
        numbers: &["ideas", "scripts", "published", "next"],
    },
    ReadyTeam {
        key: "works",
        icon: "hammer",
        color: Color::Orange,
        bots: &[
            LEAD,
            bot("stages", Shape::Arch, Color::Orange).dated(),
            bot("materials", Shape::Burst, Color::Yellow).browsing(),
            bot("payments", Shape::Clover, Color::Blue),
        ],
        numbers: &["stage", "materials", "spent", "next"],
    },
];
