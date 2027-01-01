//! What can set an automation off, in one table. A new source adds a line here and notes its event
//! in the change that causes it, with [`anarchy_store::Happening`] or `Store::note_event`.

use anarchy_store::{
    AFTER, BEFORE, BOT_DONE, BOT_FAILED, BOT_WAITS, CALLED, EVENT_CHANGED, EVENT_SOON,
    FILE_ARRIVED, ITEM_DONE, ITEM_DUE, ITEM_LATE, ITEM_MADE, MAIL_ARRIVED, MAIL_FROM, MAIL_SUBJECT,
    MEETING_ENDED, NOTICE_APP, NOTICE_ARRIVED, NOTICE_WORDS, OVER, PAGE_CHANGED, PLACE_CROSSED,
    PRICE_UNDER, QUIET, SPENT_OVER, TELEGRAM, UNDER,
};
use serde_json::{Map, Value};

/// What an automation is told of something: the fields of it that say anything.
pub(crate) fn told<const N: usize>(fields: [(&str, String); N]) -> Map<String, Value> {
    fields
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| (name.to_owned(), Value::String(value)))
        .collect()
}

pub(crate) struct Trigger {
    pub(crate) name: &'static str,
    /// What an automation may ask the event to carry.
    pub(crate) fields: &'static [&'static str],
    /// What a test uses when no such event has happened yet.
    example: &'static [(&'static str, &'static str)],
}

const THING: &[&str] = &["kind", "list"];
const LATE: &[&str] = &["kind", "list", AFTER];
const A_BOT: &[&str] = &["bot"];
const AN_EVENT: &[(&str, &str)] = &[
    ("title", "Reunião"),
    ("start", "2026-12-24T10:00"),
    ("calendar", "Trabalho"),
];
const A_THING: &[(&str, &str)] = &[
    ("kind", "task"),
    ("title", "Pagar a conta de luz"),
    ("date", "2026-12-24"),
];
const AN_ANSWER: &[(&str, &str)] = &[("name", "Nina"), ("text", "Terminei o que foi pedido.")];
const A_MESSAGE: &[(&str, &str)] = &[("text", "Cheguei em casa")];

pub(crate) const TRIGGERS: &[Trigger] = &[
    Trigger {
        name: ITEM_MADE,
        fields: THING,
        example: A_THING,
    },
    Trigger {
        name: ITEM_DONE,
        fields: THING,
        example: A_THING,
    },
    Trigger {
        name: ITEM_DUE,
        fields: THING,
        example: A_THING,
    },
    Trigger {
        name: ITEM_LATE,
        fields: LATE,
        example: A_THING,
    },
    Trigger {
        name: FILE_ARRIVED,
        fields: &["type"],
        example: &[("title", "recibo.jpg"), ("type", "image")],
    },
    Trigger {
        name: BOT_DONE,
        fields: A_BOT,
        example: AN_ANSWER,
    },
    Trigger {
        name: BOT_FAILED,
        fields: A_BOT,
        example: AN_ANSWER,
    },
    Trigger {
        name: BOT_WAITS,
        fields: &["bot", AFTER],
        example: AN_ANSWER,
    },
    Trigger {
        name: QUIET,
        fields: &["bot", AFTER],
        example: AN_ANSWER,
    },
    Trigger {
        name: EVENT_SOON,
        fields: &["calendar", BEFORE],
        example: AN_EVENT,
    },
    Trigger {
        name: EVENT_CHANGED,
        fields: &["calendar"],
        example: AN_EVENT,
    },
    Trigger {
        name: MAIL_ARRIVED,
        fields: &[MAIL_FROM, MAIL_SUBJECT, "account"],
        example: &[
            (MAIL_FROM, "Nina <nina@example.com>"),
            (MAIL_SUBJECT, "Orçamento"),
            ("account", "Trabalho"),
        ],
    },
    Trigger {
        name: NOTICE_ARRIVED,
        fields: &[NOTICE_APP, NOTICE_WORDS],
        example: &[
            (NOTICE_APP, "Banco Exemplo"),
            ("title", "Compra aprovada"),
            ("text", "Compra de R$ 45,90 em PADARIA EXEMPLO"),
        ],
    },
    Trigger {
        name: CALLED,
        fields: &[],
        example: A_MESSAGE,
    },
    Trigger {
        name: TELEGRAM,
        fields: &[],
        example: A_MESSAGE,
    },
    Trigger {
        name: PAGE_CHANGED,
        fields: &["watch"],
        example: &[
            ("title", "Vagas do curso"),
            ("address", "https://example.com/vagas"),
        ],
    },
    Trigger {
        name: PRICE_UNDER,
        fields: &["watch", UNDER],
        example: &[
            ("title", "Cadeira de escritório"),
            ("price", "449.9"),
            ("before", "520"),
            ("currency", "BRL"),
        ],
    },
    Trigger {
        name: SPENT_OVER,
        fields: &[OVER],
        example: &[
            ("amount", "1240.5"),
            ("currency", "BRL"),
            ("month", "2026-12"),
        ],
    },
    Trigger {
        name: MEETING_ENDED,
        fields: &[],
        example: &[("title", "Planejamento da semana")],
    },
    Trigger {
        name: PLACE_CROSSED,
        fields: &["place", "moved"],
        example: &[("place", "Casa"), ("moved", "arrived")],
    },
];

impl Trigger {
    pub(crate) fn of(name: &str) -> Option<&'static Self> {
        TRIGGERS.iter().find(|trigger| trigger.name == name)
    }

    pub(crate) fn example(&self) -> Map<String, Value> {
        self.example
            .iter()
            .map(|(name, value)| ((*name).to_owned(), Value::from(*value)))
            .collect()
    }
}
