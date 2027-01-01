//! What an agent does with its tools while it answers, as the person sees it.

use std::{path::Path, time::Instant};

use anarchy_engine::{Action, Deed, LineChanges, SiteAsk, SiteDeed, ToolCall};
use anarchy_platform::files;
use anarchy_store::{MessageId, Step, StepKind, StepStatus};
use anarchy_tools::text::clean;

use crate::{
    Event, adjusting, agent_browser, delivery_proof, log, planning, policy::resolve, sites,
    toolbox::only_reads, turn::Draft,
};

/// Characters kept of what a step was about.
const LONGEST_TARGET: usize = 500;

/// Whether a use of a tool may send, pay, buy or change something, so that doing it again would
/// not be safe. What it cannot tell counts as one that may.
fn may_change(call: &ToolCall) -> bool {
    match &call.action {
        Action::Read { .. }
        | Action::Search { .. }
        | Action::Fetch { .. }
        | Action::WebSearch { .. } => false,
        Action::Browser { deed, .. } => deed.changes(),
        Action::Own { .. } | Action::Other => !only_reads(&call.tool),
        _ => true,
    }
}

impl Draft<'_> {
    pub(crate) async fn begin_step(&mut self, call: &ToolCall) {
        let step = Step {
            id: call.id.clone(),
            kind: kind_of(call),
            target: cut(&self.step_target(call)),
            status: StepStatus::Running,
            took_ms: None,
            added: None,
            removed: None,
            page: matches!(call.action, Action::Browser { .. } | Action::Site { .. }),
        };
        let message_id = self.answer_id.clone();
        if delivery_proof::reads(&call.tool, &call.action) {
            self.reading.insert(call.id.clone());
        }
        self.steps.insert(
            call.id.clone(),
            (step.clone(), Instant::now(), message_id.clone()),
        );
        if let Action::Write { paths } = &call.action {
            self.writing.insert(call.id.clone(), paths.clone());
        }
        if self.turn.step.is_some() && may_change(call) {
            self.inner.store.turn_touched(self.turn.id);
        }
        self.put_step(message_id, step).await;
    }

    /// [`target_of`], but a file the person attached goes by the name they know.
    fn step_target(&self, call: &ToolCall) -> String {
        let attached = match &call.action {
            Action::Read { path } => {
                let turn = self.turn;
                self.inner
                    .files
                    .name_at(&turn.conversation_id, &turn.files, path)
            }
            _ => None,
        };
        attached.map_or_else(|| target_of(call, self.folder()), str::to_owned)
    }

    /// Keeps which files a step wrote, of those inside where the agent works.
    fn keep_written(&mut self, paths: &[String]) {
        let folder = self.folder();
        let Some(root) = resolve(folder, ".") else {
            return;
        };
        for path in paths {
            let inside = resolve(folder, path).filter(|path| path.starts_with(&root));
            if let Some(path) = inside.filter(|path| !self.made.contains(path)) {
                self.made.push(path);
            }
        }
    }

    pub(crate) async fn end_step(&mut self, id: &str, ok: bool, changes: Option<LineChanges>) {
        if let Some(paths) = self.writing.remove(id)
            && ok
        {
            self.keep_written(&paths);
        }
        let Some((step, began, message_id)) = self.steps.get_mut(id) else {
            return;
        };
        // One that was not allowed to happen did not merely fail.
        if step.status == StepStatus::Running {
            step.status = if ok {
                StepStatus::Done
            } else {
                StepStatus::Failed
            };
        }
        step.took_ms = i64::try_from(began.elapsed().as_millis()).ok();
        step.added = changes.map(|changes| changes.added);
        step.removed = changes.map(|changes| changes.removed);
        let (step, message_id) = (step.clone(), message_id.clone());
        self.put_step(message_id, step).await;
    }

    pub(crate) async fn refuse_step(&mut self, id: &str) {
        let Some((step, _, message_id)) = self.steps.get_mut(id) else {
            return;
        };
        step.status = StepStatus::Refused;
        let (step, message_id) = (step.clone(), message_id.clone());
        self.put_step(message_id, step).await;
    }

    /// Saved before it is told, and before the tool is allowed to go on.
    async fn put_step(&self, message_id: MessageId, step: Step) {
        if let Err(error) = self
            .inner
            .store
            .save_step(message_id.clone(), step.clone())
            .await
        {
            log("could not save a step", &error);
        }
        let conversation_id = &self.turn.conversation_id;
        self.inner.tell(Event::Step {
            conversation_id: conversation_id.clone(),
            message_id,
            step,
        });
        self.inner.tell_activities(conversation_id, None).await;
    }
}

pub(crate) fn kind_of(call: &ToolCall) -> StepKind {
    match &call.action {
        // Its request is shown as a change, before and after.
        Action::Outside { .. } if call.tool == adjusting::CHANGE => StepKind::Adjust,
        Action::Outside { .. } if call.tool == planning::PLAN => StepKind::Plan,
        Action::Read { .. } => StepKind::Read,
        Action::Search { .. } => StepKind::Search,
        Action::Write { .. } => StepKind::Edit,
        Action::Command { .. } => StepKind::Command,
        Action::Fetch { .. } | Action::WebSearch { .. } | Action::SecretRequest { .. } => {
            StepKind::Web
        }
        Action::Connector { .. }
        | Action::Lookup { .. }
        | Action::Own { .. }
        | Action::Outside { .. }
        | Action::Other => StepKind::Tool,
        Action::Ask { .. } => StepKind::Ask,
        Action::Browser { deed, needs, .. } => agent_browser::step_kind(*deed, *needs),
        Action::Site { deed, ask, .. } => match deed {
            SiteDeed::SignIn if *ask == SiteAsk::Form => StepKind::SignIn,
            // One the person asked to be asked about.
            SiteDeed::SignIn if *ask == SiteAsk::Yes => StepKind::Password,
            SiteDeed::SignIn => StepKind::Press,
            SiteDeed::NewPassword => StepKind::Fill,
            SiteDeed::Pay => StepKind::Pay,
            SiteDeed::Details => StepKind::Details,
            SiteDeed::Certificate => StepKind::Certificate,
        },
    }
}

/// The file, the command, the address or the name of the tool.
pub(crate) fn target_of(call: &ToolCall, folder: &Path) -> String {
    match &call.action {
        Action::Read { path } => shown(folder, path),
        Action::Search { path, pattern } => match pattern {
            Some(pattern) => format!("{} {pattern}", shown(folder, path)),
            None => shown(folder, path),
        },
        Action::Write { paths } => paths
            .iter()
            .map(|path| shown(folder, path))
            .collect::<Vec<_>>()
            .join(", "),
        Action::Command { command, .. } => command.clone(),
        Action::Fetch { url } => url.clone(),
        Action::WebSearch { query } => query.clone(),
        Action::Connector { connector, tool } | Action::Lookup { connector, tool } => {
            format!("{connector} · {tool}")
        }
        Action::SecretRequest { line, .. } => line.clone(),
        Action::Own { about } => format!("{} · {about}", call.tool),
        Action::Ask { name } => name.clone(),
        Action::Browser { on, .. } => on.clone(),
        Action::Site { site, .. } => sites::short_site(site),
        Action::Outside { .. } | Action::Other => call.tool.clone(),
    }
}

/// What is allowed by allowing it, whole, when the target alone does not say.
pub(crate) fn command_of(call: &ToolCall, folder: &Path) -> Option<String> {
    match &call.action {
        Action::Command { .. } => Some(target_of(call, folder)),
        Action::SecretRequest { written, .. } => Some(written.clone()),
        Action::Outside { shown } => Some(clean(shown).into_owned()),
        Action::Browser {
            at,
            deed: Deed::HandOver | Deed::Locate,
            ..
        } => Some(at.clone()),
        // What was filled in, a line for each.
        Action::Browser {
            last: Some(last), ..
        } => {
            let line = |(label, value): &(String, String)| {
                let one = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
                format!("{}: {}", one(label), one(value))
            };
            let rows = last.rows.iter().map(line).collect::<Vec<_>>().join("\n");
            (!rows.is_empty()).then(|| clean(&rows).into_owned())
        }
        // Where it is done, and what would be sent there.
        Action::Browser { at, .. } => {
            Some(format!("{at}\n{}", clean(&format!("{:#}", call.input))))
        }
        // Whose certificate goes is said with where it goes: one without the other decides nothing.
        Action::Site {
            deed: SiteDeed::Certificate,
            site,
            amount,
            ..
        } => amount
            .as_ref()
            .map(|whose| format!("{}\n{whose}", sites::short_site(site))),
        // The amount of a purchase, as the page asks for it.
        Action::Site { amount, .. } => amount.clone(),
        // What would be sent to the connector.
        Action::Connector { .. } => {
            let input = format!("{:#}", call.input);
            Some(format!("{}\n{}", target_of(call, folder), clean(&input)))
        }
        _ => None,
    }
}

pub(crate) fn cut(text: &str) -> String {
    text.chars().take(LONGEST_TARGET).collect()
}

/// Where a path really leads, so that a link never hides it: relative to the folder when inside.
fn shown(folder: &Path, path: &str) -> String {
    let (Some(root), Some(real)) = (resolve(folder, ""), resolve(folder, path)) else {
        return path.to_owned();
    };
    let shown = match real.strip_prefix(&root) {
        Ok(inside) if inside.as_os_str().is_empty() => Path::new("."),
        Ok(inside) => inside,
        Err(_) => &real,
    };
    files::slashed(&shown.display().to_string()).into_owned()
}
