//! Deletes what the engines keep on disk of conversations whose words were taken away, so that
//! nothing goes on remembering them.

use std::{
    error::Error,
    io,
    path::{Path, PathBuf},
};

use anarchy_engine::EngineError;
use anarchy_store::{AccountId, Engine, EngineRecord, Via};
use tokio::{fs, process::Command};
use uuid::Uuid;

use super::Engines;
use crate::{Inner, log};

/// Why one could not be deleted, which is only ever written to the log.
type Undeleted = Box<dyn Error + Send + Sync>;

/// Deletes what Claude Code keeps of session `$1` under `$2`, or where it keeps things by itself.
/// By the runner, where the tools run as another user.
const SCRIPT: &str = r#"cd "${2:-${CLAUDE_CONFIG_DIR:-$HOME/.claude}}" 2>/dev/null || exit 0
rm -rf -- projects/*/"$1".jsonl projects/*/"$1" file-history/"$1" session-env/"$1" \
    debug/"$1".txt todos/"$1"*"#;

impl Inner {
    /// Deletes every record that waits for it. One that cannot be deleted now is tried again.
    pub(crate) async fn delete_records(&self) {
        let gone = match self.store.gone_transcripts().await {
            Ok(gone) => gone,
            Err(error) => return log("could not read what is to be deleted", &error),
        };
        let mut deleted = Vec::new();
        for record in gone {
            match self.delete_record(&record).await {
                Ok(()) => deleted.push(record),
                Err(error) => log("could not delete what an engine kept", &*error),
            }
        }
        if !deleted.is_empty()
            && let Err(error) = self.store.transcripts_deleted(deleted).await
        {
            log("could not note what was deleted", &error);
        }
    }

    async fn delete_record(&self, record: &EngineRecord) -> Result<(), Undeleted> {
        match record.engine {
            Engine::Claude => {
                // Only what was made here is a path: anything else is not one of ours.
                let Ok(session) = Uuid::parse_str(&record.session) else {
                    return Ok(());
                };
                let own = record.account.parse::<AccountId>().ok();
                let folder = own.and_then(|id| self.engines.own_folder(&id, Engine::Claude));
                Ok(self.engines.delete_claude(folder, session).await?)
            }
            Engine::Codex => self.delete_thread(record).await,
            // What another tool keeps is its own: it has no way to be told.
            Engine::Acp => Ok(()),
        }
    }

    /// Codex deletes its own threads, under the account that began them.
    async fn delete_thread(&self, record: &EngineRecord) -> Result<(), Undeleted> {
        let (accounts, providers) =
            tokio::try_join!(self.store.accounts(), self.store.providers())?;
        let account = accounts
            .iter()
            .find(|account| account.id.as_str() == record.account);
        let provider = providers
            .iter()
            .find(|provider| provider.id.as_str() == record.account);
        let access = match (account, provider) {
            (Some(account), _) => self.account_access(account),
            (None, Some(provider)) => match self.access_of(&Via::Provider(provider.clone())) {
                Some(access) => access,
                None => return Ok(()),
            },
            // An account that was removed took its folder with it.
            (None, None) => return Ok(()),
        };
        let server = self.engines.codex(&access).await?;
        match server.delete_thread(&record.session).await {
            // One it says it does not have is as good as deleted.
            Err(error @ EngineError::Refused { .. }) => {
                log("Codex would not delete a thread", &error);
                Ok(())
            }
            deleted => Ok(deleted?),
        }
    }
}

impl Engines {
    /// Deletes what Claude Code keeps of one session, in the folder of an account with one of its
    /// own, or where it keeps things by itself.
    async fn delete_claude(&self, own: Option<PathBuf>, session: Uuid) -> io::Result<()> {
        self.claude.end(session);
        let session = session.to_string();
        // Windows has no shell to hand this to: there the server may remove what the bots keep.
        if let Some(runner) = self
            .runner
            .as_deref()
            .filter(|_| self.is_held() && cfg!(unix))
        {
            let deleted = Command::new(runner)
                .args(["sh", "-c", SCRIPT, "sh", &session])
                .arg(own.unwrap_or_default())
                .kill_on_drop(true)
                .status()
                .await?;
            return deleted
                .success()
                .then_some(())
                .ok_or_else(|| io::Error::other("the runner could not delete it"));
        }
        let Some(folder) = own.or_else(|| self.claude_folder()) else {
            return Ok(());
        };
        let mut projects = match fs::read_dir(folder.join("projects")).await {
            Ok(projects) => Some(projects),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        while let Some(projects) = &mut projects {
            let Some(project) = projects.next_entry().await? else {
                break;
            };
            delete(&project.path().join(format!("{session}.jsonl"))).await?;
            delete(&project.path().join(&session)).await?;
        }
        for name in ["file-history", "session-env"] {
            delete(&folder.join(name).join(&session)).await?;
        }
        delete(&folder.join("debug").join(format!("{session}.txt"))).await
    }

    /// Where the first account of Claude Code keeps things.
    fn claude_folder(&self) -> Option<PathBuf> {
        let set = self.claude_home.clone();
        set.or_else(|| std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from))
            .or_else(|| {
                let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
                Some(PathBuf::from(home?).join(".claude"))
            })
    }
}

/// Deletes a file or a folder, when it is there.
async fn delete(path: &Path) -> io::Result<()> {
    let found = match fs::symlink_metadata(path).await {
        Ok(found) => found,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if found.is_dir() {
        fs::remove_dir_all(path).await
    } else {
        fs::remove_file(path).await
    }
}
