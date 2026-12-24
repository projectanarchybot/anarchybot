//! The calls for the person to prove they are human. The proof is always theirs: the program
//! only counts how often it is asked for and notices when it was done.

use std::{collections::HashMap, sync::Arc, time::Duration};

use anarchy_browser::site_of_address;
use anarchy_engine::{Action, ToolCall};
use anarchy_store::{Answer, ApprovalId, ConversationId, PersonId};
use serde_json::Value;
use tokio::{sync::broadcast::error::RecvError, time::sleep};

use crate::{Event, Inner, gate::HAND_OVER, log};

/// At this one of one site in one run, the person is no longer called.
const TOO_MANY: u8 = 3;

/// Whether this hands the browser over for a proof of being human.
pub(crate) fn asks_a_proof(call: &ToolCall) -> bool {
    call.tool == HAND_OVER && call.input.get("proof").and_then(Value::as_bool) == Some(true)
}

/// The sites that asked for a proof in a run, and how many times.
#[derive(Debug, Default)]
pub(crate) struct ProofsAsked(HashMap<String, u8>);

impl ProofsAsked {
    /// Counts one more, and says whether the site asked too many times to call the person.
    pub(crate) fn too_many(&mut self, call: &ToolCall) -> bool {
        let Action::Browser { at, .. } = &call.action else {
            return false;
        };
        if !asks_a_proof(call) {
            return false;
        }
        let site = site_of_address(at).unwrap_or_else(|| at.clone());
        let times = self.0.entry(site).or_default();
        *times = times.saturating_add(1);
        *times >= TOO_MANY
    }
}

impl Inner {
    /// Answers the request once the person passed the proof, which gives the browser back. Ends
    /// with the request, however it is settled. Call before the request is told, so that no
    /// answer to it is missed. It is not made again after a restart: the person then gives the
    /// browser back with the button, which answers the same request.
    pub(crate) fn watch_proof(
        self: &Arc<Self>,
        conversation: ConversationId,
        id: ApprovalId,
        lasts: Duration,
    ) {
        let mut events = self.events.subscribe();
        let inner = Arc::clone(self);
        self.spawn(async move {
            // Settled, or replaced by a later call for a proof in the same conversation.
            let ended = async {
                loop {
                    match events.recv().await {
                        Ok(Event::Approval {
                            conversation_id,
                            approval,
                            ..
                        }) if conversation_id == conversation => {
                            let settled = approval.id == id && approval.answer.is_some();
                            let replaced = approval.id != id && approval.proof;
                            if settled || replaced && approval.answer.is_none() {
                                break;
                            }
                        }
                        Err(RecvError::Closed) => break,
                        _ => {}
                    }
                }
            };
            let window = conversation.to_string();
            let by = tokio::select! {
                () = ended => return,
                () = sleep(lasts) => return,
                by = inner.browsers.passed_proof(&window) => by,
            };
            let by = by
                .and_then(|one| one.parse::<PersonId>().ok())
                .filter(|one| *one != PersonId::owner());
            if let Err(error) = inner.answer_request(id, Answer::Once, by).await {
                log("could not answer for who passed the proof", &error);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use anarchy_engine::{Deed, Needs};
    use serde_json::json;

    use super::*;

    fn call(at: &str, proof: bool) -> ToolCall {
        ToolCall {
            id: "one".to_owned(),
            tool: HAND_OVER.to_owned(),
            input: json!({"task": "Mark the box", "proof": proof}),
            action: Action::Browser {
                deed: Deed::Look,
                on: String::new(),
                at: at.to_owned(),
                needs: Needs::Nothing,
                last: None,
            },
            reason: None,
        }
    }

    #[test]
    fn a_site_calls_the_person_twice_in_a_run_and_each_is_counted_apart() {
        let mut asked = ProofsAsked::default();
        let shop = |path: &str| call(&format!("https://shop.example/{path}"), true);
        assert!(!asked.too_many(&shop("one")));
        assert!(!asked.too_many(&shop("two")));
        assert!(!asked.too_many(&call("https://bank.example", true)));
        // What is not a proof is neither counted nor held back.
        assert!(!asked.too_many(&call("https://shop.example", false)));
        assert!(asked.too_many(&shop("three")));
    }
}
