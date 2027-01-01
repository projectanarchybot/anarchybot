//! What a tool is about to do, in the same words for both engines.

use serde_json::Value;

/// One use of a tool.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    /// Tells this use from the others of the turn.
    pub id: String,
    /// The name of the tool in its engine.
    pub tool: String,
    /// What it was given, without what only describes it. Keys are in order, so two uses that do
    /// the same have the same text.
    pub input: Value,
    pub action: Action,
    /// Why the engine says it wants to.
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Read {
        path: String,
    },
    /// Looks for names or text under `path`, maybe only in the files a `pattern` picks.
    Search {
        path: String,
        pattern: Option<String>,
    },
    /// Creates, changes or removes files.
    Write {
        paths: Vec<String>,
    },
    Command {
        command: String,
        /// Where it runs. Absent: where the agent works.
        cwd: Option<String>,
        /// Asks for more than the sandbox it would run in.
        escalated: bool,
    },
    Fetch {
        url: String,
    },
    WebSearch {
        query: String,
    },
    /// A tool of a connector, offered by us.
    Connector {
        connector: String,
        tool: String,
    },
    /// A read of a service by its key: it cannot change anything there.
    Lookup {
        connector: String,
        tool: String,
    },
    /// A web request of ours with secrets of the person put in.
    SecretRequest {
        /// The method and the address.
        line: String,
        /// The whole request, with no value in it.
        written: String,
    },
    /// A tool of ours that reads or proposes what the team keeps: its memory or its skills.
    Own {
        /// What it was asked about: the words, the title, the note or the name.
        about: String,
    },
    /// A tool of ours that changes something outside, which the person is always asked about.
    Outside {
        /// What will be written there.
        shown: String,
    },
    /// A tool of ours that asks a teammate to do a part of the work.
    Ask {
        name: String,
    },
    /// A use of the browser of the agent.
    Browser {
        deed: Deed,
        /// What it is done to, in few words: an address, the name of a button or of a field.
        on: String,
        /// The page it is done on, or the address to open.
        at: String,
        needs: Needs,
        /// Of a press that needs [`Needs::Confirm`].
        last: Option<Box<LastPress>>,
    },
    /// Something the server writes into the page a bot has open, for a person. The model is
    /// told no value of it.
    Site {
        deed: SiteDeed,
        /// Scheme, host and port.
        site: String,
        ask: SiteAsk,
        /// Of a payment, as the page writes it; of a certificate, whose it is.
        amount: Option<String>,
        /// Of a payment whose sum leaves no doubt. Apart, so that every other use stays small.
        bill: Option<Box<Bill>>,
    },
    /// Anything not known here.
    Other,
}

/// What is written into a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiteDeed {
    SignIn,
    NewPassword,
    Pay,
    /// The name, phone, e-mail and address.
    Details,
    /// The digital certificate, for one entry at a site.
    Certificate,
}

/// What it takes of the person before it is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiteAsk {
    Nothing,
    /// A yes.
    Yes,
    /// Their writing, in the form of the request.
    Form,
}

/// What an agent does in its browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Deed {
    Open,
    Look,
    Click,
    Type,
    Choose,
    Key,
    Scroll,
    Back,
    Wait,
    Picture,
    Download,
    /// Gives it to the person, for what only they do.
    HandOver,
    /// Asks the person where they are.
    Locate,
}

impl Deed {
    /// Whether it can change something on a site, and not only look at it.
    #[must_use]
    pub fn changes(self) -> bool {
        matches!(
            self,
            Self::Click | Self::Type | Self::Choose | Self::Key | Self::Download
        )
    }
}

/// What a use of the browser takes besides having it.
/// Each takes more than the one before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Needs {
    Nothing,
    /// The first time in this conversation at this site.
    NewSite,
    /// It sends something to the site, or takes a file from it.
    Sends,
    /// It is the last button of something: it sends, buys, books or signs. Asked every time.
    Confirm,
    /// Only the person does it: a password, a code or a payment.
    Person,
}

/// What a last button would send, as the person is asked about it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LastPress {
    /// What was filled in, each with its name.
    pub rows: Vec<(String, String)>,
    /// The one total the page shows.
    pub total: Option<String>,
    /// Tells what the page holds now from what it held when asked.
    pub stamp: String,
    /// The page as JPEG in base64, when one could be taken.
    pub picture: Option<String>,
    /// Present when the press pays a sum that leaves no doubt.
    pub bill: Option<Bill>,
}

/// What a press would pay, read by the server from an encrypted page of the bot's own browser.
/// There is none when the page leaves any doubt: nothing the page or the bot says changes it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Bill {
    /// Scheme, host and port of the page.
    pub site: String,
    pub currency: &'static str,
    pub cents: u64,
}

/// What a tool did to the lines of a file, when the engine says.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LineChanges {
    pub added: u32,
    pub removed: u32,
}

impl LineChanges {
    /// Counts the lines of a unified diff, leaving out the names of the files.
    pub(crate) fn count<'a>(&mut self, lines: impl Iterator<Item = &'a str>) {
        for line in lines {
            if line.starts_with('+') && !line.starts_with("+++ ") {
                self.added = self.added.saturating_add(1);
            } else if line.starts_with('-') && !line.starts_with("--- ") {
                self.removed = self.removed.saturating_add(1);
            }
        }
    }
}

/// The answer to a request for permission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Allow,
    /// The reason is told to the agent, by the engines that can carry one.
    Deny(String),
}
