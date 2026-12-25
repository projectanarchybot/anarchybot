//! Programs of the person's computer used as connectors: agreed to here, by who owns the server,
//! with the exact command in sight. They run as that person, with nothing of what the server
//! holds, in an empty folder of their own.

use anarchy_store::{ConnectorId, PersonId};
use anarchy_tools::{ProgramServer, Waits};

use crate::{Core, CoreError, Inner, acp_tools::words};

const LONGEST_COMMAND: usize = 2_000;

impl Inner {
    /// What a connector that is a program runs, `written` being its words as they are kept.
    pub(crate) fn program_server(
        &self,
        id: &ConnectorId,
        written: &str,
    ) -> Result<ProgramServer, CoreError> {
        if !self.programs_here {
            return Err(CoreError::Invalid("programs do not run here"));
        }
        let command = serde_json::from_str(written)
            .map_err(|_| CoreError::Invalid("this command cannot be used"))?;
        let folder = self.data.join("programs").join(id.as_str());
        Ok(ProgramServer::new(command, folder, Waits::default()))
    }
}

impl Core {
    /// Creates or changes a connector that is a program of this computer, which `person` said yes
    /// to with the command in sight.
    ///
    /// # Errors
    ///
    /// Fails where programs do not run, without the yes or the advanced mode, when the command
    /// cannot be used, or the program does not answer.
    pub async fn put_program_connector(
        &self,
        id: ConnectorId,
        name: &str,
        command: &str,
        on: bool,
        person: &PersonId,
        agreed: bool,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        if !inner.programs_here {
            return Err(CoreError::Invalid("programs do not run here"));
        }
        let advanced = inner.store.modes().await?;
        let advanced = advanced
            .iter()
            .any(|mode| mode.person_id == *person && mode.advanced);
        if !advanced || !agreed {
            return Err(CoreError::Invalid("a program is added with a yes to it"));
        }
        let words = words(command)
            .filter(|words| !words.is_empty() && command.len() <= LONGEST_COMMAND)
            .ok_or(CoreError::Invalid("this command cannot be used"))?;
        let written = serde_json::to_string(&words)
            .map_err(|_| CoreError::Invalid("this command cannot be used"))?;
        self.put_program(id, name, written, on).await
    }
}
