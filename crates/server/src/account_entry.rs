//! A sign-in of an account as the app is told of it.

use anarchy_core::{AccountEntry, EntryFailure, EntryStep};

use crate::wire::{EntryInfo, Payload};

pub(crate) fn told(entry: AccountEntry) -> Payload {
    let (step, failure) = match entry.step {
        EntryStep::Starting => ("starting", None),
        EntryStep::Waiting => ("waiting", None),
        EntryStep::Checking => ("checking", None),
        EntryStep::Done => ("done", None),
        EntryStep::Failed(failure) => ("failed", Some(named(failure))),
    };
    let (code_carried, setting) = (entry.code_carried(), entry.setting());
    Payload::Entry(Some(EntryInfo {
        code_carried,
        setting,
        id: entry.id,
        engine: entry.engine,
        address: entry.address,
        code: entry.code,
        takes_code: entry.takes_code,
        step,
        failure,
    }))
}

fn named(failure: EntryFailure) -> &'static str {
    match failure {
        EntryFailure::Code => "code",
        EntryFailure::Expired => "expired",
        EntryFailure::Refused => "refused",
        EntryFailure::Network => "network",
        EntryFailure::Missing => "missing",
        EntryFailure::Old => "old",
        EntryFailure::Other => "other",
    }
}
