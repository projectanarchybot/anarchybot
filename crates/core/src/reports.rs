//! Research with its sources, and the file it is delivered as. The bot gives what it found piece
//! by piece and each with its source; the file is written here, so that no claim goes without one,
//! and a comparison always says where and when each price was.

use std::{
    fmt::Write as _,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use anarchy_engine::{Action, Deed, OfferedTool, ToolReply, text_property};
use anarchy_store::{
    Attachment, AttachmentId, AttachmentKind, ConversationId, Language, MadeFile, MessageId,
    PersonId, Site, TurnId,
};
use anarchy_tools::Address;
use jiff::Timestamp;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::time::Instant;

use crate::{
    CoreError, Inner, now,
    toolbox::{asker_of, own_reply, own_use},
};

const BEGIN: &str = "research_begin";
const DELIVER: &str = "report_deliver";
/// The ceiling of one research: what keeps it from going on, and spending, without end.
const MOST_SEARCHES: u32 = 8;
const MOST_PAGES: u32 = 20;
const LONGEST_RESEARCH: Duration = Duration::from_secs(10 * 60);
/// What the bot is told when a research reached its ceiling.
pub(crate) const CEILING: &str = "The research reached its ceiling. Deliver what you have with \
    report_deliver, listing under `unconfirmed` what you could not check.";

const MOST_SOURCES: usize = 30;
const MOST_CLAIMS: usize = 60;
const MOST_ROWS: usize = 100;
const MOST_COLUMNS: usize = 8;
const LONGEST_PIECE: usize = 600;

pub(crate) fn report_tools() -> [OfferedTool; 2] {
    let numbers = json!({"type": "array", "items": {"type": "integer"}});
    let source = json!({"type": "object", "properties": {
        "url": {"type": "string"}, "title": {"type": "string"},
    }, "required": ["url", "title"]});
    let claim = json!({"type": "object", "properties": {
        "text": {"type": "string"}, "sources": numbers, "disputed": {"type": "boolean"},
    }, "required": ["text", "sources"]});
    let row = json!({"type": "object", "properties": {
        "cells": {"type": "array", "items": {"type": "string"}}, "source": {"type": "integer"},
    }, "required": ["cells", "source"]});
    [
        OfferedTool::new(
            BEGIN,
            "Call it before a research of several searches. It says how far you may go.",
            &[("question", text_property("What is being researched"))],
            &["question"],
        ),
        OfferedTool::new(
            DELIVER,
            "Delivers as a file in the conversation a report where each claim has its sources, \
             numbered from 1, or a comparison of prices as a spreadsheet. Sources that disagree: \
             one claim, `disputed`.",
            &[
                ("title", json!({"type": "string"})),
                ("summary", text_property("What the file is, in one line")),
                ("sources", json!({"type": "array", "items": source})),
                ("claims", json!({"type": "array", "items": claim})),
                (
                    "unconfirmed",
                    json!({"type": "array", "items": {"type": "string"}}),
                ),
                (
                    "columns",
                    json!({"type": "array", "items": {"type": "string"},
                    "description": "Of a comparison, with the price; site and date are added"}),
                ),
                ("rows", json!({"type": "array", "items": row})),
            ],
            &["title", "summary", "sources"],
        ),
    ]
}

#[derive(Debug, Deserialize)]
struct Claim {
    text: String,
    sources: Vec<usize>,
    #[serde(default)]
    disputed: bool,
}

#[derive(Debug, Deserialize)]
struct Row {
    cells: Vec<String>,
    source: usize,
}

#[derive(Debug, Deserialize)]
struct Source {
    url: String,
    title: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Report {
    title: String,
    summary: String,
    sources: Vec<Source>,
    #[serde(default)]
    claims: Vec<Claim>,
    #[serde(default)]
    unconfirmed: Vec<String>,
    #[serde(default)]
    columns: Vec<String>,
    #[serde(default)]
    rows: Vec<Row>,
}

#[derive(Debug, Deserialize)]
pub(crate) enum ReportRequest {
    #[serde(rename = "research_begin")]
    Begin { question: String },
    #[serde(rename = "report_deliver")]
    Deliver(Report),
}

impl ReportRequest {
    /// `None` for another tool.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[BEGIN, DELIVER], tool, input)
    }

    pub(crate) fn about(&self) -> String {
        match self {
            Self::Begin { question } => question.clone(),
            Self::Deliver(report) => report.title.clone(),
        }
    }
}

/// A research under way in one turn.
#[derive(Debug)]
struct Going {
    question: String,
    searches: u32,
    pages: u32,
    until: Instant,
    delivered: bool,
}

/// What one turn has of research and where its files go.
#[derive(Debug)]
pub(crate) struct Researcher {
    inner: Arc<Inner>,
    /// Absent in a process started ahead.
    turn: Option<TurnId>,
    conversation_id: ConversationId,
    answer: MessageId,
    going: Mutex<Option<Going>>,
}

impl Researcher {
    pub(crate) fn new(
        inner: Arc<Inner>,
        turn: Option<TurnId>,
        conversation_id: ConversationId,
        answer: MessageId,
    ) -> Self {
        Self {
            inner,
            turn,
            conversation_id,
            answer,
            going: Mutex::default(),
        }
    }

    fn going(&self) -> MutexGuard<'_, Option<Going>> {
        self.going.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Counts a use of the web against the ceiling of a research. `false` once it was reached.
    pub(crate) fn allows(&self, action: &Action) -> bool {
        let mut going = self.going();
        let Some(going) = going.as_mut() else {
            return true;
        };
        let (count, most) = match action {
            Action::WebSearch { .. } => (&mut going.searches, MOST_SEARCHES),
            Action::Fetch { .. }
            | Action::Browser {
                deed: Deed::Open, ..
            } => (&mut going.pages, MOST_PAGES),
            _ => return true,
        };
        *count += 1;
        *count <= most && Instant::now() < going.until
    }

    /// The question of a research that was begun and never delivered.
    pub(crate) fn unfinished(&self) -> Option<String> {
        let going = self.going();
        let going = going.as_ref().filter(|going| !going.delivered);
        going.map(|going| going.question.clone())
    }

    pub(crate) async fn run(&self, request: ReportRequest) -> ToolReply {
        own_reply(
            self.done(request).await,
            "an agent could not deliver a report",
            "It could not be delivered.",
        )
    }

    async fn done(&self, request: ReportRequest) -> Result<String, CoreError> {
        match request {
            ReportRequest::Begin { question } => {
                *self.going() = Some(Going {
                    question,
                    searches: 0,
                    pages: 0,
                    until: Instant::now() + LONGEST_RESEARCH,
                    delivered: false,
                });
                Ok(format!(
                    "Tell the person now, in one sentence, that this takes a few minutes. You may \
                     make {MOST_SEARCHES} searches and read {MOST_PAGES} pages. Then call \
                     report_deliver."
                ))
            }
            ReportRequest::Deliver(report) => {
                let (person, language, today) = self.reader().await?;
                let file = written(&report, language, &today)?;
                self.keep(person, file).await?;
                if let Some(going) = self.going().as_mut() {
                    going.delivered = true;
                }
                Ok("Delivered under your answer. Say in a few lines what matters.".to_owned())
            }
        }
    }

    /// Whom it is for, their language and the day there.
    async fn reader(&self) -> Result<(PersonId, Language, String), CoreError> {
        let inner = &self.inner;
        let person = asker_of(inner, self.turn, "nobody is known to have asked").await?;
        let language = inner.language_of(person.clone()).await?;
        let (zone, _) = inner.zone_of(Some(person.clone())).await?;
        let today = Timestamp::from_millisecond(now()).unwrap_or_default();
        let today = today.to_zoned_datetime(zone).date();
        let pattern = match language {
            Language::Pt => "%d/%m/%Y",
            Language::En => "%Y-%m-%d",
        };
        Ok((person, language, today.strftime(pattern).to_string()))
    }

    /// Delivers what a research that was cut short had found: what was said and the pages read.
    pub(crate) async fn deliver_found(&self, said: &str, read: Vec<String>) {
        let Some(question) = self.unfinished() else {
            return;
        };
        if said.trim().is_empty() && read.is_empty() {
            return;
        }
        let delivered = async {
            let (person, language, _) = self.reader().await?;
            self.keep(person, found(&question, said, read, language))
                .await
        };
        if let Err(error) = delivered.await {
            crate::log("could not deliver what a research found", &error);
        }
    }

    async fn keep(&self, by: PersonId, file: File) -> Result<(), CoreError> {
        let attachment = Attachment {
            id: AttachmentId::random(),
            name: file.name,
            bytes: i64::try_from(file.content.len()).map_err(|_| CoreError::TooBig)?,
            kind: AttachmentKind::Text,
            extension: file.extension.to_owned(),
            heard: None,
            said_in: None,
            message_id: None,
            pages: None,
            made: Some(MadeFile {
                message: self.answer.clone(),
                detail: file.detail,
                sources: file.sources,
            }),
        };
        let conversation = self.conversation_id.clone();
        self.inner
            .keep_made(conversation, attachment, &file.content, by)
            .await
    }
}

/// A file ready to be kept.
#[derive(Debug)]
struct File {
    name: String,
    extension: &'static str,
    content: String,
    detail: String,
    sources: Vec<Site>,
}

/// A title as the name of a file.
fn file_name(title: &str, extension: &str) -> String {
    let title: String = title
        .chars()
        .filter(|one| !one.is_control() && !matches!(one, '/' | '\\' | ':' | '"' | '<' | '>'))
        .take(100)
        .collect();
    let title = title.trim();
    let title = if title.is_empty() { "report" } else { title };
    format!("{title}.{extension}")
}

/// The addresses that may be shown as sources: of the web, and nothing else a link could do.
fn site(url: &str, title: &str) -> Option<Site> {
    let web = url.starts_with("https://") || url.starts_with("http://");
    (web && Address::parse(url).is_ok()).then(|| Site {
        url: url.to_owned(),
        title: crate::prompt::cut_line(title, 200),
    })
}

/// Words of the file, in the language of who reads it.
fn words(language: Language) -> [&'static str; 6] {
    match language {
        Language::Pt => [
            "Não consegui confirmar",
            "Fontes",
            "as fontes discordam",
            "Site",
            "Data",
            "Parado antes do fim: o que foi achado até então",
        ],
        Language::En => [
            "I could not confirm",
            "Sources",
            "the sources disagree",
            "Site",
            "Date",
            "Stopped before the end: what was found until then",
        ],
    }
}

fn written(report: &Report, language: Language, today: &str) -> Result<File, CoreError> {
    let wrong = |why| Err(CoreError::Invalid(why));
    if report.sources.is_empty() || report.sources.len() > MOST_SOURCES {
        return wrong("give the sources, 30 at the most");
    }
    let Some(sources) = report
        .sources
        .iter()
        .map(|one| site(&one.url, &one.title))
        .collect::<Option<Vec<_>>>()
    else {
        return wrong("each source is an http or https address");
    };
    let pieces = report
        .claims
        .iter()
        .map(|claim| &claim.text)
        .chain(&report.unconfirmed)
        .chain(report.rows.iter().flat_map(|row| &row.cells));
    if report.claims.len() > MOST_CLAIMS
        || report.rows.len() > MOST_ROWS
        || report.columns.len() > MOST_COLUMNS
        || pieces
            .into_iter()
            .any(|one| one.chars().count() > LONGEST_PIECE)
    {
        return wrong("it is too long: keep what matters");
    }
    let known = |number: &usize| (1..=sources.len()).contains(number);
    let (content, extension) = if report.rows.is_empty() {
        if report.claims.is_empty() && report.unconfirmed.is_empty() {
            return wrong("there is nothing in it");
        }
        if report
            .claims
            .iter()
            .any(|claim| claim.sources.is_empty() || !claim.sources.iter().all(known))
        {
            return wrong("each claim needs a source; what has none goes under `unconfirmed`");
        }
        (research(report, &sources, language), "md")
    } else {
        let fits = |row: &Row| row.cells.len() == report.columns.len() && known(&row.source);
        if !report.rows.iter().all(fits) {
            return wrong("each row has a cell for each column and the number of its source");
        }
        (spreadsheet(report, &sources, language, today), "csv")
    };
    Ok(File {
        name: file_name(&report.title, extension),
        extension,
        content,
        detail: crate::prompt::cut_line(&report.summary, 200),
        sources,
    })
}

fn research(report: &Report, sources: &[Site], language: Language) -> String {
    let [unconfirmed, listed, disputed, ..] = words(language);
    let mut text = format!("# {}\n\n{}\n\n", report.title, report.summary);
    // Writing to a string never fails.
    for claim in &report.claims {
        let _ = write!(text, "- {}", claim.text);
        for number in &claim.sources {
            let _ = write!(text, " [[{number}]]({})", sources[number - 1].url);
        }
        if claim.disputed {
            let _ = write!(text, " ({disputed})");
        }
        text.push('\n');
    }
    if !report.unconfirmed.is_empty() {
        let _ = write!(text, "\n## {unconfirmed}\n\n");
        for piece in &report.unconfirmed {
            let _ = writeln!(text, "- {piece}");
        }
    }
    let _ = write!(text, "\n## {listed}\n\n");
    for (number, source) in (1..).zip(sources) {
        let _ = writeln!(text, "{number}. [{}]({})", source.title, source.url);
    }
    text
}

fn spreadsheet(report: &Report, sources: &[Site], language: Language, today: &str) -> String {
    let [.., site_column, date_column, _] = words(language);
    let mut text = String::new();
    let mut line = |cells: &[&str]| {
        let cells: Vec<_> = cells.iter().map(|one| cell(one)).collect();
        text.push_str(&cells.join(","));
        text.push('\n');
    };
    let mut header: Vec<_> = report.columns.iter().map(String::as_str).collect();
    header.extend([site_column, date_column]);
    line(&header);
    for row in &report.rows {
        let mut cells: Vec<_> = row.cells.iter().map(String::as_str).collect();
        cells.extend([sources[row.source - 1].url.as_str(), today]);
        line(&cells);
    }
    text
}

/// One cell of a CSV file. What a spreadsheet would take for a formula is written as text.
fn cell(written: &str) -> String {
    let mut letters = written.chars();
    let formula = match letters.next() {
        Some('=' | '+' | '@' | '\t' | '\r') => true,
        Some('-') => !letters.next().is_some_and(|next| next.is_ascii_digit()),
        _ => false,
    };
    let kept = written.replace(['\n', '\r'], " ");
    let quote = if formula { "'" } else { "" };
    format!("\"{quote}{}\"", kept.replace('"', "\"\""))
}

fn found(question: &str, said: &str, read: Vec<String>, language: Language) -> File {
    let [_, listed, .., stopped] = words(language);
    let sources: Vec<_> = read
        .iter()
        .filter_map(|url| site(url, url))
        .take(MOST_SOURCES)
        .collect();
    let mut content = format!("# {question}\n\n{stopped}.\n\n{}\n", said.trim());
    if !sources.is_empty() {
        let _ = write!(content, "\n## {listed}\n\n");
        for source in &sources {
            let _ = writeln!(content, "- {}", source.url);
        }
    }
    File {
        name: file_name(question, "md"),
        extension: "md",
        content,
        detail: stopped.to_owned(),
        sources,
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;
    use crate::{toolbox::told_size, watches::tools::watching_tool};

    fn report(input: Value) -> Result<Report, serde_json::Error> {
        serde_json::from_value(input)
    }

    fn sources() -> Value {
        json!([
            {"url": "https://um.example/a", "title": "Um"},
            {"url": "https://dois.example/b", "title": "Dois"},
        ])
    }

    /// What these add to each turn of a bot that reaches the web, in characters.
    #[test]
    fn the_tools_stay_small() {
        let size = told_size(&report_tools()) + told_size(&[watching_tool()]);

        assert!(size < 3_000, "{size}");
    }

    #[test]
    fn each_claim_goes_with_its_source_and_a_disagreement_is_said() -> Result<()> {
        let report = report(json!({
            "title": "Pousadas", "summary": "O que se sabe", "sources": sources(),
            "claims": [{"text": "Abre às 8", "sources": [1, 2], "disputed": true}],
            "unconfirmed": ["O preço em fevereiro"],
        }))?;

        let file = written(&report, Language::Pt, "23/12/2026")?;

        assert_eq!(file.name, "Pousadas.md");
        assert!(file.content.contains(
            "- Abre às 8 [[1]](https://um.example/a) [[2]](https://dois.example/b) \
             (as fontes discordam)"
        ));
        assert!(
            file.content
                .contains("## Não consegui confirmar\n\n- O preço em fevereiro")
        );
        Ok(())
    }

    #[test]
    fn a_claim_without_a_source_is_refused_and_so_is_an_address_that_is_not_of_the_web()
    -> Result<()> {
        for input in [
            json!({"title": "t", "summary": "s", "sources": sources(),
                "claims": [{"text": "x", "sources": []}]}),
            json!({"title": "t", "summary": "s", "sources": sources(),
                "claims": [{"text": "x", "sources": [3]}]}),
            json!({"title": "t", "summary": "s",
                "sources": [{"url": "javascript:alert(1)", "title": "x"}],
                "claims": [{"text": "x", "sources": [1]}]}),
        ] {
            assert!(written(&report(input)?, Language::En, "d").is_err());
        }
        Ok(())
    }

    #[test]
    fn a_comparison_says_where_and_when_and_carries_no_formula() -> Result<()> {
        let report = report(json!({
            "title": "Preços: a/b", "summary": "2 lojas", "sources": sources(),
            "columns": ["Item", "Preço"],
            "rows": [
                {"cells": ["=HYPERLINK(1)", "R$ 10,00"], "source": 1},
                {"cells": ["Uma \"boa\"", "-5"], "source": 2},
            ],
        }))?;

        let file = written(&report, Language::Pt, "23/12/2026")?;

        assert_eq!(file.name, "Preços ab.csv");
        assert_eq!(
            file.content,
            "\"Item\",\"Preço\",\"Site\",\"Data\"\n\
             \"'=HYPERLINK(1)\",\"R$ 10,00\",\"https://um.example/a\",\"23/12/2026\"\n\
             \"Uma \"\"boa\"\"\",\"-5\",\"https://dois.example/b\",\"23/12/2026\"\n"
        );
        Ok(())
    }

    #[test]
    fn what_was_found_until_the_stop_is_kept_with_its_pages() {
        let file = found(
            "Qual pousada?",
            "A do Sol fica perto.",
            vec![
                "https://um.example/a".to_owned(),
                "pousada perto".to_owned(),
            ],
            Language::Pt,
        );

        assert!(file.content.contains("Parado antes do fim"));
        assert!(file.content.contains("A do Sol fica perto."));
        assert_eq!(file.sources.len(), 1);
    }
}
