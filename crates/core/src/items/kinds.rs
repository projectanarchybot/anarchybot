//! The kinds of things, one table: a new one costs an entry here and nothing else.

use serde_json::{Map, Value};

/// Longest text of a field.
const LONGEST_FIELD: usize = 2_000;
/// Entries of a list, such as the phones of a contact.
const MOST_ENTRIES: usize = 20;
const HOUR: u32 = 60;
const DAY: u32 = 24 * HOUR;

/// What a field holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Type {
    Text,
    Number,
    /// `{"cents": 1234, "currency": "BRL"}`
    Money,
    /// `YYYY-MM-DD`
    Date,
    /// `["HH:MM"]`
    Times,
    Texts,
    /// Sealed with the key of the vault, and shown only by its end.
    Secret,
    Choice(&'static [&'static str]),
}

impl Type {
    fn asks(self) -> String {
        match self {
            Self::Text => "a text".to_owned(),
            Self::Number => "a number".to_owned(),
            Self::Money => r#"{"cents": integer, "currency": "BRL"}"#.to_owned(),
            Self::Date => "YYYY-MM-DD".to_owned(),
            Self::Times => r#"["HH:MM"]"#.to_owned(),
            Self::Texts => "a list of texts".to_owned(),
            Self::Secret => "a text, kept sealed".to_owned(),
            Self::Choice(choices) => choices.join(" or "),
        }
    }

    pub(crate) fn takes(self, value: &Value) -> bool {
        let short = |text: &str| text.len() <= LONGEST_FIELD;
        let texts = |value: &Value, takes: &dyn Fn(&str) -> bool| {
            value.as_array().is_some_and(|list| {
                list.len() <= MOST_ENTRIES && list.iter().all(|one| one.as_str().is_some_and(takes))
            })
        };
        match self {
            Self::Text | Self::Secret => value.as_str().is_some_and(short),
            Self::Number => value.is_number(),
            Self::Money => value.as_object().is_some_and(|money| {
                money.len() == 2
                    && money.get("cents").is_some_and(Value::is_i64)
                    && money
                        .get("currency")
                        .and_then(Value::as_str)
                        .is_some_and(|code| {
                            code.len() == 3 && code.bytes().all(|byte| byte.is_ascii_uppercase())
                        })
            }),
            Self::Date => value
                .as_str()
                .is_some_and(|text| super::schedule::date(text).is_some()),
            Self::Times => {
                texts(value, &|text| super::schedule::is_time(text))
                    && value.as_array().is_some_and(|list| !list.is_empty())
            }
            Self::Texts => texts(value, &short),
            Self::Choice(choices) => value.as_str().is_some_and(|text| choices.contains(&text)),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Field {
    pub(crate) name: &'static str,
    pub(crate) holds: Type,
    pub(crate) needed: bool,
}

/// Where the date of a thing comes from when none is said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dated {
    No,
    /// The day it was noted.
    Today,
    /// A field of its own.
    By(&'static str),
    /// The next anniversary of a field, every year.
    Birthday(&'static str),
}

#[derive(Debug)]
pub(crate) struct Kind {
    pub(crate) name: &'static str,
    pub(crate) fields: &'static [Field],
    /// Done is a mark on a day, and the thing goes on.
    pub(crate) marks: bool,
    /// Minutes before its date it is told. Absent: only when asked.
    pub(crate) warns: Option<u32>,
    /// Everybody's unless said otherwise.
    pub(crate) shared: bool,
    pub(crate) dated: Dated,
    /// A card of the board, with a stage and who does it.
    pub(crate) staged: bool,
}

impl Kind {
    pub(crate) fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|field| field.name == name)
    }

    /// What it asks for, as the model is told.
    pub(crate) fn asks(&self) -> String {
        if self.fields.is_empty() {
            return format!("A {} has no fields of its own.", self.name);
        }
        let fields: Vec<_> = self
            .fields
            .iter()
            .map(|field| {
                let needed = if field.needed { ", needed" } else { "" };
                format!("{}: {}{needed}", field.name, field.holds.asks())
            })
            .collect();
        format!("Fields of {} in data: {}.", self.name, fields.join("; "))
    }

    /// Whether the fields are all of this kind, each of its type, and none needed is missing.
    pub(crate) fn check(&self, data: &Map<String, Value>) -> Result<(), String> {
        for (name, value) in data {
            // The marks of a habit are written only by marking it done.
            if self.marks && name == MARKS {
                continue;
            }
            let field = self
                .field(name)
                .ok_or_else(|| format!("{} has no field {name}. {}", self.name, self.asks()))?;
            // Sealed already, it is no longer what was typed.
            let sealed = field.holds == Type::Secret && value.is_object();
            if !sealed && !field.holds.takes(value) {
                let asks = field.holds.asks();
                return Err(format!("{name} of {} takes {asks}", self.name));
            }
        }
        match self
            .fields
            .iter()
            .find(|field| field.needed && !data.contains_key(field.name))
        {
            Some(field) => Err(format!(
                "{} needs {}. {}",
                self.name,
                field.name,
                self.asks()
            )),
            None => Ok(()),
        }
    }
}

/// The kind with times of the day, a last day and, when it insists, no quiet hours.
pub(crate) const MEDICINE: &str = "medicine";
/// The days a habit was done, kept in its data.
pub(crate) const MARKS: &str = "marks";

const fn field(name: &'static str, holds: Type) -> Field {
    Field {
        name,
        holds,
        needed: false,
    }
}

const fn needed(name: &'static str, holds: Type) -> Field {
    Field {
        name,
        holds,
        needed: true,
    }
}

const fn kind(name: &'static str, fields: &'static [Field]) -> Kind {
    Kind {
        name,
        fields,
        marks: false,
        warns: None,
        shared: false,
        dated: Dated::No,
        staged: false,
    }
}

pub(crate) const KINDS: [Kind; 19] = [
    Kind {
        warns: Some(0),
        staged: true,
        ..kind("task", &[])
    },
    Kind {
        warns: Some(0),
        ..kind("reminder", &[])
    },
    Kind {
        shared: true,
        ..kind("entry", &[field("quantity", Type::Text)])
    },
    // One of a menu, on its day: what it asks for is compared with the list of shopping.
    Kind {
        shared: true,
        ..kind("meal", &[field("ingredients", Type::Texts)])
    },
    Kind {
        marks: true,
        warns: Some(0),
        ..kind("habit", &[needed("per_week", Type::Number)])
    },
    kind(
        "goal",
        &[field("target", Type::Text), field("progress", Type::Number)],
    ),
    Kind {
        warns: Some(DAY),
        ..kind(
            "bill",
            &[
                needed("amount", Type::Money),
                field("pay_code", Type::Text),
                field("payee", Type::Text),
            ],
        )
    },
    Kind {
        dated: Dated::Today,
        ..kind(
            "expense",
            &[
                needed("amount", Type::Money),
                field("category", Type::Text),
                field("where", Type::Text),
                field(
                    "from",
                    Type::Choice(&["written", "photo", "voice", "notice"]),
                ),
            ],
        )
    },
    Kind {
        warns: Some(DAY),
        ..kind(
            "subscription",
            &[
                needed("amount", Type::Money),
                needed("every", Type::Choice(&["month", "year"])),
                field("how_to_cancel", Type::Text),
                field("used", Type::Date),
            ],
        )
    },
    Kind {
        warns: Some(0),
        dated: Dated::Birthday("birthday"),
        ..kind(
            "contact",
            &[
                field("phones", Type::Texts),
                field("mails", Type::Texts),
                field("birthday", Type::Date),
                field("how_known", Type::Text),
                // Only what the person said: nothing here tells when two people spoke.
                field("last_talked", Type::Date),
            ],
        )
    },
    Kind {
        warns: Some(30 * DAY),
        dated: Dated::By("expires"),
        ..kind(
            "document",
            &[field("number", Type::Secret), field("expires", Type::Date)],
        )
    },
    kind(
        "parcel",
        &[
            field("code", Type::Text),
            field("carrier", Type::Text),
            field("last_state", Type::Text),
            field("from", Type::Choice(&["notice"])),
        ],
    ),
    Kind {
        warns: Some(7 * DAY),
        ..kind(
            "upkeep",
            &[
                field("of", Type::Choice(&["car", "home"])),
                field("km", Type::Number),
                // What the car shows, as the person last said, to tell how far is left to `km`.
                field("km_now", Type::Number),
            ],
        )
    },
    Kind {
        marks: true,
        warns: Some(0),
        ..kind(
            "medicine",
            &[
                field("dose", Type::Text),
                needed("times", Type::Times),
                field("until", Type::Date),
            ],
        )
    },
    Kind {
        warns: Some(HOUR),
        ..kind(
            "appointment",
            &[
                field("where", Type::Text),
                field("with", Type::Text),
                field("bring", Type::Text),
            ],
        )
    },
    Kind {
        dated: Dated::Today,
        ..kind(
            "health",
            &[
                field("symptom", Type::Text),
                field("measure", Type::Text),
                field("value", Type::Number),
            ],
        )
    },
    kind(
        "bookmark",
        &[field("address", Type::Text), field("summary", Type::Text)],
    ),
    Kind {
        dated: Dated::Today,
        ..kind("diary", &[])
    },
    // A list of its own, kept though empty; the things in it say its name.
    kind("list", &[]),
];

pub(crate) fn of(name: &str) -> Result<&'static Kind, String> {
    KINDS.iter().find(|kind| kind.name == name).ok_or_else(|| {
        let names: Vec<_> = KINDS.iter().map(|kind| kind.name).collect();
        format!("there is no kind {name}: use one of {}", names.join(", "))
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn data(value: Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn a_kind_takes_only_its_fields_of_their_types_and_needs_some() -> Result<(), String> {
        let bill = of("bill")?;
        let money = json!({"cents": 1990, "currency": "BRL"});

        assert_eq!(bill.check(&data(json!({"amount": money}))), Ok(()));
        let wrong = [
            json!({}),
            json!({"amount": 19.9}),
            json!({"amount": {"cents": 19.9, "currency": "BRL"}}),
            json!({"amount": {"cents": 1, "currency": "real"}}),
            json!({"amount": money, "color": "red"}),
        ];
        for wrong in wrong {
            assert!(bill.check(&data(wrong.clone())).is_err(), "{wrong}");
        }
        assert!(of("note").is_err());
        Ok(())
    }

    #[test]
    fn every_kind_has_a_name_of_its_own_and_dates_from_its_own_fields() {
        for (index, kind) in KINDS.iter().enumerate() {
            assert!(KINDS[..index].iter().all(|other| other.name != kind.name));
            if let Dated::By(name) | Dated::Birthday(name) = kind.dated {
                assert_eq!(kind.field(name).map(|field| field.holds), Some(Type::Date));
            }
        }
    }
}
