//! How much care the yes to a request takes: whether it may be given with others, one by one, or
//! only by holding the button. In doubt, the more careful.

use anarchy_engine::{Action, Needs, SiteDeed};
use anarchy_store::Weight;
use serde_json::Value;

use super::{
    Doing,
    apps::{self, any_of, words},
};
use crate::{adjusting, planning};

/// Words of a last button that spends money.
const PAY: [&str; 18] = [
    "pagar",
    "pagamento",
    "payment",
    "pague",
    "pay",
    "comprar",
    "compre",
    "buy",
    "order",
    "pedido",
    "checkout",
    "purchase",
    "finalizar",
    "transferir",
    "transfer",
    "pix",
    "doar",
    "donate",
];
/// Words of a last button that books. Booking is asked with one yes, as its drawing has it, even
/// where the page leaves no doubt of the sum.
const BOOK: [&str; 4] = ["reservar", "reserva", "reserve", "book"];
/// Words of a last button that makes something public.
const PUBLISH: [&str; 7] = [
    "publicar", "publique", "publish", "postar", "post", "public", "tweet",
];
const ERASE: [&str; 8] = [
    "excluir", "apagar", "deletar", "remover", "delete", "remove", "erase", "clear",
];
const ALL: [&str; 7] = [
    "tudo",
    "todos",
    "todas",
    "all",
    "everything",
    "conta",
    "account",
];
/// Commands that only add to what is there, by how they begin. Anything else may delete, send or
/// publish, and is answered by itself.
const ADDS: [&str; 10] = [
    "mkdir ",
    "touch ",
    "git add ",
    "git commit ",
    "git switch -c ",
    "git checkout -b ",
    "cargo add ",
    "cargo fmt",
    "npm install",
    "pip install ",
];

/// What the yes to this use takes. `warned`: a second look asked for what would have gone by
/// itself. `known`: whom an e-mail goes to is all known to the person.
pub(crate) fn weigh(doing: &Doing<'_>, input: &Value, warned: bool, known: bool) -> Weight {
    let weight = of_action(doing, input, known);
    if warned {
        weight.max(Weight::Alone)
    } else {
        weight
    }
}

fn of_action(doing: &Doing<'_>, input: &Value, known: bool) -> Weight {
    match doing.action {
        Action::Read { .. }
        | Action::Search { .. }
        | Action::WebSearch { .. }
        | Action::Lookup { .. }
        | Action::Own { .. }
        | Action::Ask { .. } => Weight::Light,
        Action::Command { command, .. } => of_command(command),
        Action::Connector { .. } => of_app(doing, input),
        Action::Site {
            deed: SiteDeed::Pay,
            ..
        } => Weight::Hold,
        Action::Browser {
            needs: Needs::Confirm,
            on,
            last,
            ..
        } => {
            let words = words(on);
            // Held for a payment the server is sure of, or one the button names. A sum that is
            // only shown on the page takes one yes, by itself.
            let pays = any_of(&words, &PAY)
                || !any_of(&words, &BOOK) && last.as_ref().is_some_and(|last| last.bill.is_some());
            let erases_all = any_of(&words, &ERASE) && any_of(&words, &ALL);
            if pays || any_of(&words, &PUBLISH) || erases_all {
                Weight::Hold
            } else {
                Weight::Alone
            }
        }
        Action::Outside { .. } => of_own_tool(doing.tool, input, known),
        Action::Write { .. }
        | Action::Fetch { .. }
        | Action::SecretRequest { .. }
        | Action::Browser { .. }
        | Action::Site { .. }
        | Action::Other => Weight::Alone,
    }
}

/// One of our tools that reaches outside.
fn of_own_tool(tool: &str, input: &Value, known: bool) -> Weight {
    match tool {
        adjusting::CHANGE => match count(input, &["removed", "remove"]) {
            0 | 1 => Weight::Alone,
            _ => Weight::Hold,
        },
        planning::PLAN => Weight::Alone,
        "mail_send" if known => Weight::Light,
        "calendar_put" if input.get("remove") != Some(&Value::Bool(true)) => Weight::Light,
        // A note to someone of this server, and a page the server goes on looking at.
        "note_to_person" | "wait_for" => Weight::Light,
        _ => Weight::Alone,
    }
}

/// A tool of a connected app, by what the app says of it and what its name says.
fn of_app(doing: &Doing<'_>, input: &Value) -> Weight {
    let Some(app) = doing.app else {
        return Weight::Alone;
    };
    let words = words(app.tool);
    if doing.pays()
        || apps::pays(app.tool, false)
        || any_of(&words, &PUBLISH)
        || apps::wipes(app.tool)
    {
        return Weight::Hold;
    }
    // Whoever is named by an address may be somebody new.
    if apps::stays_put(app.tool) && !names_somebody(input) {
        Weight::Light
    } else {
        Weight::Alone
    }
}

fn of_command(command: &str) -> Weight {
    let low = command.to_ascii_lowercase();
    let segments: Vec<&str> = low
        .split(['\n', ';', '|', '&'])
        .map(str::trim)
        .filter(|one| !one.is_empty())
        .collect();
    if segments.iter().any(|one| publishes_or_erases_all(one)) {
        return Weight::Hold;
    }
    let hides = low.contains('>') || low.contains("$(") || low.contains('`');
    let only_adds = !segments.is_empty()
        && segments
            .iter()
            .all(|one| ADDS.iter().any(|start| one.starts_with(start)));
    if only_adds && !hides {
        Weight::Light
    } else {
        Weight::Alone
    }
}

fn publishes_or_erases_all(command: &str) -> bool {
    // A statement inside quotes is read as well: `psql -c 'drop table x'`.
    let words: Vec<&str> = command
        .split(|c: char| c.is_whitespace() || c == '\'' || c == '"')
        .filter(|one| !one.is_empty())
        .collect();
    let word = |one: &str| words.contains(&one);
    let flag = |letter: char| {
        words.iter().any(|one| {
            one.strip_prefix('-')
                .is_some_and(|flags| !flags.starts_with('-') && flags.contains(letter))
        })
    };
    let publishes = word("publish")
        || word("deploy")
        || word("twine") && word("upload")
        || word("docker") && word("push")
        || word("gh") && word("release");
    let forced = word("git")
        && (word("push") && (flag('f') || word("--force") || word("--delete") || word("--mirror"))
            || word("reset") && word("--hard")
            || word("clean") && flag('f'));
    let removes = word("rm") && (flag('r') || word("--recursive") || command.contains('*'))
        || word("rmdir") && word("/s")
        || word("remove-item") && word("-recurse")
        || word("find") && word("-delete");
    let drops =
        word("drop") && (word("table") || word("database") || word("schema")) || word("truncate");
    publishes || forced || removes || drops
}

/// How many of the texts in `value` are one of `said`.
fn count(value: &Value, said: &[&str]) -> usize {
    match value {
        Value::String(text) => usize::from(said.contains(&text.as_str())),
        Value::Array(list) => list.iter().map(|one| count(one, said)).sum(),
        Value::Object(map) => map.values().map(|one| count(one, said)).sum(),
        _ => 0,
    }
}

/// Whether an input names somebody a message could reach: an address, or a list of recipients.
fn names_somebody(value: &Value) -> bool {
    match value {
        Value::String(text) => text.contains('@'),
        Value::Array(list) => list.iter().any(names_somebody),
        Value::Object(map) => map.iter().any(|(key, value)| {
            matches!(
                key.as_str(),
                "to" | "cc" | "bcc" | "attendees" | "guests" | "recipients" | "invitees"
            ) || names_somebody(value)
        }),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use anarchy_engine::{Bill, Deed, LastPress};
    use anarchy_store::ConnectorId;
    use serde_json::json;

    use super::*;
    use crate::policy::AppTool;

    fn of(tool: &str, action: &Action, input: &Value) -> Weight {
        let doing = Doing {
            tool,
            action,
            app: None,
            charges: None,
            folder: Path::new("/nowhere"),
            watched: None,
        };
        weigh(&doing, input, false, false)
    }

    fn command(text: &str) -> Action {
        Action::Command {
            command: text.to_owned(),
            cwd: None,
            escalated: false,
        }
    }

    #[test]
    fn what_publishes_or_erases_all_takes_a_held_button() {
        for text in [
            "npm publish",
            "cargo publish --dry-run",
            "docker push casa/bot",
            "git push --force origin main",
            "git push -f",
            "rm -rf pasta",
            "cd /tmp && rm -r dados",
            "rm *.txt",
            "psql -c 'DROP TABLE pedidos'",
            "git reset --hard HEAD~1",
        ] {
            assert_eq!(
                of("shell", &command(text), &Value::Null),
                Weight::Hold,
                "{text}"
            );
        }
    }

    #[test]
    fn what_may_delete_or_send_is_answered_by_itself_and_what_only_adds_is_not() {
        for text in [
            "git push origin main",
            "rm nota.txt",
            "curl https://exemplo.com",
            "python tarefa.py",
            "echo oi > lista.txt",
            "mkdir a && scp a casa:",
            "cargo add serde; sh -c x",
        ] {
            assert_eq!(
                of("shell", &command(text), &Value::Null),
                Weight::Alone,
                "{text}"
            );
        }
        for text in ["cargo add serde", "mkdir relatorios && git add ."] {
            assert_eq!(
                of("shell", &command(text), &Value::Null),
                Weight::Light,
                "{text}"
            );
        }
    }

    /// A last button of a page: what it shows as total, and whether the server is sure it pays.
    fn press(on: &str, total: Option<&str>, sure: bool) -> Weight {
        let action = Action::Browser {
            deed: Deed::Click,
            on: on.to_owned(),
            at: "https://loja.exemplo.com".to_owned(),
            needs: Needs::Confirm,
            last: Some(Box::new(LastPress {
                total: total.map(str::to_owned),
                bill: sure.then(|| Bill {
                    site: "https://loja.exemplo.com".to_owned(),
                    currency: "BRL",
                    cents: 148_000,
                }),
                ..LastPress::default()
            })),
        };
        of("browser_press", &action, &Value::Null)
    }

    #[test]
    fn a_last_button_is_held_for_a_payment_that_is_sure_or_named() {
        assert_eq!(press("Confirmar", Some("R$ 1.480,00"), true), Weight::Hold);
        assert_eq!(press("Confirmar pagamento", None, false), Weight::Hold);
        assert_eq!(press("Pagar a reserva", None, false), Weight::Hold);
    }

    #[test]
    fn a_sum_only_shown_and_a_booking_take_one_yes_by_themselves() {
        assert_eq!(
            press("Confirmar", Some("R$ 1.480,00"), false),
            Weight::Alone
        );
        assert_eq!(press("Reservar", Some("R$ 1.480,00"), true), Weight::Alone);
        assert_eq!(press("Book now", Some("US$ 90.00"), true), Weight::Alone);
        assert_eq!(press("Salvar", None, false), Weight::Alone);
    }

    #[test]
    fn mail_goes_together_only_to_whom_is_known_and_a_warning_weighs() {
        let sends = Action::Outside {
            shown: String::new(),
        };
        let doing = Doing {
            tool: "mail_send",
            action: &sends,
            app: None,
            charges: None,
            folder: Path::new("/nowhere"),
            watched: None,
        };
        assert_eq!(weigh(&doing, &json!({}), false, true), Weight::Light);
        assert_eq!(weigh(&doing, &json!({}), false, false), Weight::Alone);
        assert_eq!(weigh(&doing, &json!({}), true, true), Weight::Alone);
        assert_eq!(
            of("calendar_put", &sends, &json!({"remove": true})),
            Weight::Alone
        );
        assert_eq!(
            of("calendar_put", &sends, &json!({"title": "Dentista"})),
            Weight::Light
        );
        assert_eq!(of("unknown", &sends, &json!({})), Weight::Alone);
    }

    #[test]
    fn apps_that_pay_or_publish_are_held_and_new_people_go_by_themselves() {
        let id = ConnectorId::random();
        let weight = |tool: &str, pays: bool, input: Value| {
            let action = Action::Connector {
                connector: "Loja".to_owned(),
                tool: tool.to_owned(),
            };
            let doing = Doing {
                tool,
                action: &action,
                app: Some(AppTool {
                    id: &id,
                    app: "Loja",
                    tool,
                    reads: false,
                    pays,
                }),
                charges: None,
                folder: Path::new("/nowhere"),
                watched: None,
            };
            weigh(&doing, &input, false, false)
        };
        assert_eq!(weight("create_order", false, json!({})), Weight::Hold);
        assert_eq!(weight("publish_page", false, json!({})), Weight::Hold);
        assert_eq!(weight("publishPage", false, json!({})), Weight::Hold);
        assert_eq!(weight("delete_row", false, json!({})), Weight::Alone);
        assert_eq!(weight("send_message", false, json!({})), Weight::Alone);
        assert_eq!(weight("create_task", false, json!({})), Weight::Light);
        assert_eq!(
            weight(
                "create_event",
                false,
                json!({"attendees": ["a@exemplo.com"]})
            ),
            Weight::Alone
        );
        assert_eq!(weight("update_note", true, json!({})), Weight::Hold);
    }
}
