//! What each role may ask. The screen hides what it cannot do; this is what refuses.

use anarchy_store::Role;

use crate::wire::Command;

/// The least that may ask this. Without a wildcard, so that a new command does not build until
/// someone decides.
pub(crate) fn least(command: &Command) -> Role {
    match command {
        // Reading, and what is of the asking browser alone.
        Command::Start { .. }
        | Command::Open { .. }
        | Command::Older { .. }
        | Command::Project { .. }
        | Command::Search { .. }
        | Command::Usage { .. }
        | Command::Answered
        | Command::Watching { .. }
        | Command::Handoffs { .. }
        | Command::Profile { .. }
        | Command::WholeFile { .. }
        | Command::Routines
        | Command::Memory
        | Command::MemoryPage { .. }
        | Command::MemoryVersions { .. }
        | Command::SearchMemory { .. }
        | Command::MemoryNotes { .. }
        | Command::Skills
        | Command::Skill { .. }
        | Command::SkillVersions { .. }
        | Command::Settings
        | Command::Subscribe { .. }
        | Command::Unsubscribe
        | Command::EndSession { .. } => Role::Viewer,
        // Giving orders to the team.
        Command::Create { .. }
        | Command::Send { .. }
        | Command::Steer { .. }
        | Command::Reassign { .. }
        | Command::Stop { .. }
        | Command::Resume { .. }
        | Command::WaitReset { .. }
        | Command::Answer { .. }
        | Command::Typing { .. }
        | Command::RenameConversation { .. }
        | Command::RemoveConversation { .. }
        | Command::RemoveAttachment { .. }
        | Command::CreateAgent { .. }
        | Command::UpdateAgent { .. }
        | Command::RemoveAgent { .. }
        | Command::Assemble { .. }
        | Command::StopAssembly
        | Command::PutRoutine { .. }
        | Command::RemoveRoutine { .. }
        | Command::RunRoutine { .. }
        | Command::NewCallAddress { .. }
        | Command::PutMemoryPage { .. }
        | Command::RemoveMemoryPage { .. }
        | Command::RestoreMemoryVersion { .. }
        | Command::RemoveMemoryNote { .. }
        | Command::AnswerProposal { .. }
        | Command::PutSkill { .. }
        | Command::RemoveSkill { .. }
        | Command::RestoreSkillVersion { .. }
        | Command::RefuseSkillProposal { .. }
        | Command::PreviewPorts
        | Command::OpenPreview { .. } => Role::Member,
        // The accounts, the keys, the money, the computer and the people.
        Command::SetLimit { .. }
        | Command::SetKey { .. }
        | Command::Connect { .. }
        | Command::PutAccount { .. }
        | Command::UseAccount { .. }
        | Command::RemoveAccount { .. }
        | Command::SetAccountChoices { .. }
        | Command::PutProvider { .. }
        | Command::RemoveProvider { .. }
        | Command::TestProvider { .. }
        | Command::PutSecret { .. }
        | Command::RemoveSecret { .. }
        | Command::PutConnector { .. }
        | Command::RemoveConnector { .. }
        | Command::SignIn { .. }
        | Command::FinishSignIn { .. }
        | Command::SignOut { .. }
        | Command::Folders { .. }
        | Command::AddProject { .. }
        | Command::SkillFolder { .. }
        | Command::Terminals
        | Command::OpenTerminal { .. }
        | Command::ResizeTerminal { .. }
        | Command::CloseTerminal { .. }
        | Command::SetTerminal { .. }
        | Command::BackUp
        | Command::NewCode
        | Command::ConnectTelegram { .. }
        | Command::NewTelegramCode
        | Command::DisconnectTelegram
        | Command::SetNotices { .. }
        | Command::SetNoticeText { .. }
        | Command::People
        | Command::Invite { .. }
        | Command::InviteLink { .. }
        | Command::RemoveInvite { .. }
        | Command::SetRole { .. }
        | Command::RemovePerson { .. }
        | Command::Rename { .. } => Role::Owner,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashSet};

    use anyhow::Result;
    use serde_json::Value;

    use super::*;

    /// Every command as a tab writes it, under the least role that may ask it. The test of the
    /// socket reads the same file.
    const TABLE: &str = include_str!("roles.json");

    #[test]
    fn each_command_takes_its_role() -> Result<()> {
        let table: BTreeMap<Role, Vec<Value>> = serde_json::from_str(TABLE)?;
        let mut kinds = HashSet::new();
        for (role, commands) in &table {
            for written in commands {
                let command: Command = serde_json::from_value(written.clone())?;
                assert_eq!(least(&command), *role, "{written}");
                kinds.insert(written["type"].to_string());
            }
        }
        // One of each, so that none is left out of the file.
        assert_eq!(kinds.len(), 95);
        Ok(())
    }
}
