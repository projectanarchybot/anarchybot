//! What the buttons of the chats say when pressed, and what a request reads like there.

use std::borrow::Cow;

use anarchy_store::{Answer, ApprovalId, Asked, Item, ItemId, StepKind, Way};
use anarchy_tools::{Button, fits, text::is_hidden};

use super::words::Words;
use crate::items::Pressed;

/// The longest name of a thing on a button, in characters.
const LONGEST_LABEL: usize = 60;

/// What a pressed button asks for.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Meant<'a> {
    /// An answer to a request: yes or no, or yes by the way to one step of a flow.
    Request(ApprovalId, Answer, Option<u32>),
    /// What a button of a reminder does to its thing, while it is at the time told.
    Reminder(Pressed, ItemId, &'a str),
    /// A thing of a list was done. The message shows every list, or only that of the thing.
    Entry { id: ItemId, one_list: bool },
}

/// The data of a button says what it is about and what to do, and nothing more.
pub(super) fn meant(data: &str) -> Option<Meant<'_>> {
    let (answer, rest) = data.split_once(':')?;
    let request = |answer| Some(Meant::Request(rest.parse().ok()?, answer, None));
    let reminder = |pressed| {
        let (id, stamp) = rest.split_once(':')?;
        Some(Meant::Reminder(pressed, id.parse().ok()?, stamp))
    };
    let entry = |one_list| {
        let id = rest.parse().ok()?;
        Some(Meant::Entry { id, one_list })
    };
    match answer {
        "a" => request(Answer::Once),
        "r" => request(Answer::Refuse),
        "d" => reminder(Pressed::Done),
        "h" => reminder(Pressed::InAnHour),
        "t" => reminder(Pressed::Tomorrow),
        "x" => entry(false),
        "y" => entry(true),
        to => {
            let to = to.parse().ok()?;
            Some(Meant::Request(rest.parse().ok()?, Answer::Once, Some(to)))
        }
    }
}

/// What a request asks for, with whatever would hide or reorder it made visible: it is read to
/// decide.
pub(super) fn asked_for(asked: &Asked) -> String {
    let approval = &asked.approval;
    let text = match (&approval.command, approval.kind) {
        // What is paid says nothing without where.
        (Some(amount), StepKind::Pay) => Cow::Owned(format!("{} · {amount}", approval.target)),
        (command, _) => Cow::Borrowed(command.as_ref().unwrap_or(&approval.target)),
    };
    visible(&text)
}

pub(super) fn visible(text: &str) -> String {
    text.chars().fold(String::new(), |mut shown, c| {
        if is_hidden(c) {
            shown.push_str(&format!("<U+{:04X}>", u32::from(c)));
        } else {
            shown.push(c);
        }
        shown
    })
}

/// The message about a request, and whether it shows all of it: without all of it, nothing can be
/// decided from the chat. `screen` says where to go for what only the person at it does, and
/// `limit` is the most one message of the chat takes.
pub(super) fn request_text(
    who: &str,
    about: &str,
    words: &Words,
    screen: Option<&str>,
    limit: usize,
) -> (String, bool) {
    let after = screen.map_or_else(String::new, |how| format!("\n\n{} {how}", words.needs_you));
    let whole = format!("{who}: {}\n\n{about}{after}", words.request);
    if fits(&whole, limit) {
        (whole, true)
    } else {
        let short = format!("{who}: {}\n\n{}{after}", words.request, words.too_long);
        (short, false)
    }
}

fn button(label: &str, data: String) -> Button {
    Button {
        label: label.to_owned().into(),
        data,
    }
}

/// The buttons of a request: yes and no, or, where the person has to say which way the flow
/// goes, one for each way and no. A serious one, `coded`, has no yes to press: it takes the code
/// of the program.
pub(super) fn request_buttons(
    id: &ApprovalId,
    ways: &[Way],
    words: &Words,
    coded: bool,
) -> Vec<Button> {
    let way = |way: &Way| {
        let when = way.when.as_deref().unwrap_or_default();
        button(when, format!("{}:{id}", way.to))
    };
    let mut buttons = match ways {
        _ if coded => Vec::new(),
        [] => vec![button(words.allow, format!("a:{id}"))],
        ways => ways.iter().map(way).collect(),
    };
    buttons.push(button(words.refuse, format!("r:{id}")));
    buttons
}

/// The buttons of a reminder say which thing, of which time, and what to do with it.
pub(super) fn reminder_buttons(item: &ItemId, stamp: &str, words: &Words) -> Vec<Button> {
    let one = |label, answer| button(label, format!("{answer}:{item}:{stamp}"));
    vec![
        one(words.done, 'd'),
        one(words.in_an_hour, 'h'),
        one(words.tomorrow, 't'),
    ]
}

/// One button for each thing still to do, which marks it.
pub(super) fn entry_buttons(entries: &[Item], one_list: bool) -> Vec<Button> {
    let answer = if one_list { 'y' } else { 'x' };
    let one = |entry: &Item| {
        let label: String = entry.title.chars().take(LONGEST_LABEL).collect();
        button(&visible(&label), format!("{answer}:{}", entry.id))
    };
    entries.iter().map(one).collect()
}

#[cfg(test)]
mod tests {
    use anarchy_store::Language;

    use super::{super::words, *};

    #[test]
    fn a_button_says_only_what_it_is_about_and_what_to_do() {
        let id = ApprovalId::random();
        let words = words::of(Language::En);

        let buttons = request_buttons(&id, &[], words, false);
        let answers: Vec<_> = buttons.iter().map(|one| meant(&one.data)).collect();
        assert_eq!(
            answers,
            [
                Some(Meant::Request(id.clone(), Answer::Once, None)),
                Some(Meant::Request(id.clone(), Answer::Refuse, None)),
            ]
        );
        let way = Way {
            to: 11,
            when: Some("Se couber".to_owned()),
        };
        let buttons = request_buttons(&id, &[way], words, false);
        assert!(buttons[0].data.len() <= 64, "{}", buttons[0].data);
        let chosen = Some(Meant::Request(id, Answer::Once, Some(11)));
        assert_eq!(meant(&buttons[0].data), chosen);
        for wrong in ["", "a", "q:abc", "always:abc", "a:not valid", "x:not valid"] {
            assert_eq!(meant(wrong), None, "{wrong}");
        }
        let item = ItemId::random();
        for button in reminder_buttons(&item, "2027-01-01", words) {
            assert!(button.data.len() <= 64, "{}", button.data);
            let read = match meant(&button.data) {
                Some(Meant::Reminder(_, id, stamp)) => Some((id, stamp)),
                _ => None,
            };
            assert_eq!(read, Some((item.clone(), "2027-01-01")));
        }
    }

    #[test]
    fn a_request_too_long_to_show_has_no_buttons() {
        let words = words::of(Language::En);
        let (short, whole) = request_text("Nina", "ls", words, None, 2000);
        assert!(whole && short.ends_with("ls"));

        let (long, whole) = request_text("Nina", &"x".repeat(5000), words, None, 2000);
        assert!(!whole && fits(&long, 2000) && !long.contains("xxxx"));
    }
}
