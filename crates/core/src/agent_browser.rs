//! The browser of the agents, as the team gives it to them and to the person.

use std::{collections::HashSet, path::PathBuf, sync::Arc, time::Duration};

use anarchy_browser::{Browsers, IDLE, LocalPorts, Request, Setup, Use, Viewer};
use anarchy_engine::{Deed, Needs, ToolReply};
use anarchy_store::{Answer, ConversationId, PersonId, StepKind};

use crate::{Core, CoreError, prompt};

/// What the browser of the agents is run with.
#[derive(Debug, Clone)]
pub struct Browsing {
    /// The Chromium of the machine. Without one, no agent gets a browser.
    pub program: Option<PathBuf>,
    /// Holds the profile of each agent.
    pub profiles: PathBuf,
    /// Off only inside a container.
    pub sandbox: bool,
    /// How long one left alone is kept.
    pub idle: Duration,
    /// The names the server is reached by, which no page reaches.
    pub closed_hosts: Vec<String>,
    /// The ports of the server, which are no app of a project.
    pub own_ports: Vec<u16>,
    /// The `find` that lists what listens.
    pub find: PathBuf,
}

impl Browsing {
    /// With no browser.
    pub(crate) fn none(data: &std::path::Path) -> Self {
        Self {
            program: None,
            profiles: data.join("browser"),
            sandbox: true,
            idle: IDLE,
            closed_hosts: Vec::new(),
            own_ports: Vec::new(),
            find: PathBuf::from("find"),
        }
    }

    pub(crate) fn start(self) -> std::io::Result<Arc<Browsers>> {
        let find = Arc::new(self.find.clone());
        let own: Arc<HashSet<u16>> = Arc::new(self.own_ports.into_iter().collect());
        let ports: LocalPorts = Arc::new(move |folder| {
            let (find, own) = (Arc::clone(&find), Arc::clone(&own));
            Box::pin(async move {
                let mut ports = anarchy_tools::listening(&find, folder.as_ref()).await;
                ports.retain(|port| !own.contains(port));
                ports
            })
        });
        Ok(Browsers::new(Setup {
            program: self.program,
            profiles: std::path::absolute(self.profiles)?,
            sandbox: self.sandbox,
            find: self.find,
            closed: self.closed_hosts,
            ports,
            idle: self.idle,
        }))
    }
}

/// One use of the browser, ready to be done.
pub(crate) struct Browse {
    pub(crate) browsers: Arc<Browsers>,
    pub(crate) using: Use,
    /// What it was judged to take, and where.
    pub(crate) needs: Needs,
    pub(crate) at: String,
}

impl Browse {
    pub(crate) async fn run(self) -> ToolReply {
        let mut done = self.browsers.act(self.using, self.needs, &self.at).await;
        if let Some(page) = done.page {
            done.text.push('\n');
            done.text.push_str(&prompt::marked(&page));
        }
        ToolReply {
            text: done.text,
            ok: done.ok,
            picture: done.picture,
        }
    }
}

/// A use of a tool of the browser whose input makes no sense.
pub(crate) fn misused(why: &str) -> ToolReply {
    ToolReply::failed(format!("The tool was not understood: {why}."))
}

/// What the step of a use of the browser is shown as.
pub(crate) fn step_kind(deed: Deed, needs: Needs) -> StepKind {
    if needs == Needs::Person {
        return StepKind::Handover;
    }
    match deed {
        Deed::Open | Deed::Back => StepKind::Web,
        Deed::Look | Deed::Wait | Deed::Scroll | Deed::Picture => StepKind::Read,
        Deed::Click | Deed::Choose | Deed::Key | Deed::Download => StepKind::Press,
        Deed::Type => StepKind::Fill,
        Deed::HandOver => StepKind::Handover,
    }
}

/// Whether this is a tool of the browser, and what it was asked.
pub(crate) fn parse(tool: &str, input: &serde_json::Value) -> Option<Result<Request, String>> {
    Request::parse(tool, input)
}

impl Core {
    /// Whether this machine has a browser to give to agents.
    #[must_use]
    pub fn has_browser(&self) -> bool {
        self.inner.browsers.available()
    }

    /// The browser of a conversation, for the person to look at, and to take over when `acts`.
    ///
    /// # Errors
    ///
    /// Fails when there is no such conversation.
    pub async fn watch_browser(
        &self,
        conversation_id: ConversationId,
        acts: bool,
    ) -> Result<Viewer, CoreError> {
        let browsers = &self.inner.browsers;
        let viewer = browsers.watch(&conversation_id.to_string(), acts);
        self.inner.store.conversation(conversation_id).await?;
        Ok(viewer)
    }

    /// The person gives the browser back, which answers whoever waited for them to do something
    /// in it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read or written.
    pub async fn give_browser_back(
        &self,
        conversation_id: &ConversationId,
        viewer: &Viewer,
        by: Option<PersonId>,
    ) -> Result<(), CoreError> {
        viewer.give_back();
        for asked in self.inner.store.waiting_requests().await? {
            if asked.conversation_id == *conversation_id
                && asked.approval.kind == StepKind::Handover
            {
                self.inner
                    .answer_request(asked.approval.id, Answer::Once, by.clone())
                    .await?;
            }
        }
        Ok(())
    }
}
