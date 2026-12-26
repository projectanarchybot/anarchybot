//! What a tab asks of the form of a flow.

use anarchy_core::CoreError;
use anarchy_store::{FlowId, FormPlan};
use serde::Serialize;

use crate::{
    form_page::FORMS,
    session::Session,
    wire::{Command, Payload},
};

/// The form of a flow, as a tab shows it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ShownForm {
    flow_id: FlowId,
    /// Absent: the flow has no form yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    form: Option<FormPlan>,
    receiving: bool,
    /// What is sent to whoever is to fill it.
    #[serde(skip_serializing_if = "Option::is_none")]
    link: Option<String>,
    /// Whether people of other machines reach the program, without which a link opens nothing.
    linkable: bool,
}

impl Session {
    pub(crate) async fn flow_form(&self, command: Command) -> Result<Option<Payload>, CoreError> {
        let core = &self.app.core;
        let person = self.who.person.clone();
        let id = match command {
            Command::FlowForm { id } => {
                self.flow_shown(&id).await?;
                id
            }
            Command::PutFlowForm { id, form } => {
                self.flow_shown(&id).await?;
                core.put_flow_form(id.clone(), form, person).await?;
                id
            }
            Command::SwitchFlowForm { id, on } => {
                self.flow_shown(&id).await?;
                core.switch_flow_form(id.clone(), on, person).await?;
                id
            }
            Command::NewFlowFormLink { id } => {
                self.flow_shown(&id).await?;
                core.new_flow_form_link(id.clone()).await?;
                id
            }
            // Only those of the forms come here.
            _ => return Ok(None),
        };
        let kept = core.flow_form(id.clone()).await?;
        let outside = self.app.access.web_address();
        let token = kept.as_ref().and_then(|kept| kept.token.as_deref());
        let link = outside
            .as_ref()
            .zip(token)
            .map(|(outside, token)| format!("{outside}{FORMS}/{token}"));
        Ok(Some(Payload::FlowForm(Box::new(ShownForm {
            flow_id: id,
            receiving: kept.as_ref().is_some_and(|kept| kept.receiving),
            form: kept.map(|kept| kept.plan),
            link,
            linkable: outside.is_some(),
        }))))
    }
}
