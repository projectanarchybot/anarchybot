//! What a tool of a connected app does, told by its name. One whose name does not say counts as
//! the riskiest.

use anarchy_store::{Area, Reach};

const ERASES: [&str; 14] = [
    "delete", "remove", "destroy", "drop", "purge", "clear", "trash", "wipe", "erase", "empty",
    "revoke", "cancel", "reset", "discard",
];
const READS: [&str; 15] = [
    "get", "list", "search", "read", "find", "fetch", "show", "view", "query", "describe", "count",
    "check", "lookup", "download", "preview",
];
const CHANGES: [&str; 42] = [
    "create", "add", "new", "update", "edit", "set", "send", "post", "write", "move", "rename",
    "reply", "forward", "draft", "mark", "share", "upload", "insert", "append", "publish",
    "schedule", "book", "reserve", "order", "buy", "purchase", "pay", "transfer", "checkout",
    "invite", "react", "comment", "submit", "approve", "assign", "upsert", "save", "make", "put",
    "patch", "replace", "archive",
];
/// Words of a tool by which something reaches somebody.
const REACHES: [&str; 8] = [
    "send", "post", "reply", "forward", "share", "invite", "comment", "react",
];
const PAYS: [&str; 22] = [
    "pay",
    "payment",
    "payments",
    "buy",
    "purchase",
    "checkout",
    "order",
    "transfer",
    "transfers",
    "pix",
    "withdraw",
    "charge",
    "refund",
    "refunds",
    "payout",
    "payouts",
    "cashout",
    "pagar",
    "pagamento",
    "comprar",
    "reembolso",
    "estorno",
];
/// Words that may move money where the service is one that does: in doubt, it is asked.
const AT_MONEY: [&str; 24] = [
    "invoice",
    "invoices",
    "subscription",
    "capture",
    "trade",
    "swap",
    "deposit",
    "send",
    "payable",
    "billing",
    "boleto",
    "cobranca",
    "fatura",
    "credit",
    "balance",
    "price",
    "discount",
    "coupon",
    "cancel",
    "confirm",
    "execute",
    "approve",
    "finalize",
    "transferir",
];
/// Words of a tool that makes what is paid for by the piece.
const MAKES_ALONE: [&str; 8] = [
    "generate",
    "render",
    "synthesize",
    "synthesise",
    "animate",
    "upscale",
    "dub",
    "tts",
];
/// Words that make, which spend only when what is made is one of [`MEDIA`].
const MAKES: [&str; 4] = ["create", "make", "speak", "clone"];
const MEDIA: [&str; 12] = [
    "image", "images", "picture", "photo", "video", "voice", "audio", "speech", "music", "song",
    "avatar", "art",
];
/// Words after which anything may happen.
const ANYTHING: [&str; 4] = ["run", "execute", "exec", "sql"];
/// Words of a tool that publishes or deals with a password.
const OWNERS_ALONE: [&str; 12] = [
    "publish",
    "post",
    "share",
    "upload",
    "comment",
    "tweet",
    "password",
    "passwords",
    "credential",
    "credentials",
    "senha",
    "publicar",
];
/// What, with a word that erases, takes everything with it.
const EVERYTHING: [&str; 4] = ["all", "everything", "account", "database"];

const AREAS: [(Area, &[&str]); 5] = [
    (
        Area::Calendar,
        &["calendar", "event", "events", "meeting", "appointment"],
    ),
    (Area::Mail, &["mail", "email", "emails", "gmail", "inbox"]),
    (
        Area::Messages,
        &[
            "message", "messages", "send", "reply", "post", "chat", "sms", "whatsapp", "telegram",
            "slack", "comment", "dm",
        ],
    ),
    (
        Area::Purchases,
        &[
            "pay",
            "payment",
            "buy",
            "purchase",
            "checkout",
            "order",
            "book",
            "booking",
            "reserve",
            "reservation",
            "cart",
        ],
    ),
    (
        Area::Files,
        &[
            "file", "files", "document", "doc", "drive", "folder", "sheet",
        ],
    ),
];

/// The words of a name, however they are joined.
pub(crate) fn words(name: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut lower = false;
    for c in name.chars() {
        let starts = c.is_ascii_uppercase() && lower;
        if (starts || !c.is_alphanumeric()) && !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        lower = c.is_lowercase() || c.is_ascii_digit();
        if c.is_alphanumeric() {
            word.extend(c.to_lowercase());
        }
    }
    words.extend((!word.is_empty()).then_some(word));
    words
}

pub(crate) fn any_of(words: &[String], list: &[&str]) -> bool {
    words.iter().any(|word| list.contains(&word.as_str()))
}

/// The least an app must be allowed for this tool to be used.
pub(crate) fn needed(tool: &str) -> Reach {
    let words = words(tool);
    if any_of(&words, &ERASES) || any_of(&words, &ANYTHING) {
        Reach::All
    } else if any_of(&words, &CHANGES) {
        Reach::Changes
    } else if any_of(&words, &READS) {
        Reach::Reads
    } else {
        Reach::All
    }
}

/// Whether its name says that it only looks or changes something where it is: it erases nothing,
/// runs nothing and reaches nobody.
pub(crate) fn stays_put(tool: &str) -> bool {
    needed(tool) != Reach::All && !any_of(&words(tool), &REACHES)
}

/// Whether using it may spend money, which is always asked. `moves_money` is of a service that
/// deals in it, where more names, and a name that says nothing, are taken as doing so.
pub(crate) fn pays(tool: &str, moves_money: bool) -> bool {
    let need = needed(tool);
    let words = words(tool);
    need != Reach::Reads
        && (any_of(&words, &PAYS)
            || moves_money && (need == Reach::All || any_of(&words, &AT_MONEY)))
}

/// Whether it pays, deletes, publishes or touches a password, or its name does not say what it
/// does: none of these is answered by who stands in for the person.
pub(crate) fn keeps_to_owner(tool: &str) -> bool {
    needed(tool) == Reach::All || pays(tool, false) || any_of(&words(tool), &OWNERS_ALONE)
}

/// Whether its name says that using it spends credits: it buys, or makes pictures, video or
/// voice.
pub(crate) fn spends(tool: &str) -> bool {
    let words = words(tool);
    needed(tool) != Reach::Reads
        && (pays(tool, false)
            || any_of(&words, &MAKES_ALONE)
            || any_of(&words, &MAKES) && any_of(&words, &MEDIA))
}

/// Whether it would take everything away, which is never done.
pub(crate) fn wipes(tool: &str) -> bool {
    let words = words(tool);
    any_of(&words, &["wipe", "destroy"]) || any_of(&words, &ERASES) && any_of(&words, &EVERYTHING)
}

/// What a tool is about, by its name and the one of its app.
pub(crate) fn areas(app: &str, tool: &str) -> impl Iterator<Item = Area> + use<> {
    let mut words_of = words(app);
    words_of.extend(words(tool));
    AREAS
        .into_iter()
        .filter(move |(_, list)| any_of(&words_of, list))
        .map(|(area, _)| area)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_is_as_risky_as_its_name_says_and_more_when_it_says_nothing() {
        for (tool, reach) in [
            ("search_contacts", Reach::Reads),
            ("listEvents", Reach::Reads),
            ("get-or-create-page", Reach::Changes),
            ("send_message", Reach::Changes),
            ("createInvoice", Reach::Changes),
            ("delete_file", Reach::All),
            ("list_and_delete", Reach::All),
            ("run_query", Reach::All),
            ("execute", Reach::All),
            ("contacts", Reach::All),
        ] {
            assert_eq!(needed(tool), reach, "{tool}");
        }
    }

    #[test]
    fn what_makes_pictures_or_voice_spends_and_the_rest_does_not() {
        for tool in [
            "generate_image",
            "textToSpeech_tts",
            "create_video",
            "buy_ticket",
        ] {
            assert!(spends(tool), "{tool}");
        }
        for tool in ["create_event", "list_images", "get_video", "send_message"] {
            assert!(!spends(tool), "{tool}");
        }
    }

    #[test]
    fn money_and_wiping_are_told_apart() {
        for tool in [
            "create_order",
            "sendPix",
            "checkout",
            "refund_payment",
            "criar_pagamento",
        ] {
            assert!(pays(tool, false), "{tool}");
        }
        assert!(!pays("list_orders", false) && !pays("create_event", false));
        // Where money moves, what may move it and what says nothing are asked.
        for tool in ["create_invoice", "cancel_subscription", "execute", "settle"] {
            assert!(pays(tool, true), "{tool}");
        }
        assert!(!pays("create_invoice", false) && !pays("get_balance", true));
        assert!(!pays("update_contact", true));
        assert!(wipes("delete_all_rows") && wipes("wipe") && wipes("deleteAccount"));
        assert!(!wipes("delete_row") && !wipes("list_all"));
        let found: Vec<_> = areas("Loja", "add_to_cart").collect();
        assert_eq!(found, [Area::Purchases]);
    }
}
