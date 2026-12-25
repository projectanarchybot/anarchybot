//! Programs of the person's computer used as connectors.

use std::time::Duration;

use anarchy_store::{ConnectorId, PersonId};
use anarchy_tools::{McpError, ProgramServer, Waits};
use anyhow::{Context, Result};
use engine_lab::Team;
use serde_json::json;

use super::fake;

/// A fake program that behaves as said, spoken to with short patience.
fn program(behaviour: &str, folder: &tempfile::TempDir) -> ProgramServer {
    let words = vec![
        env!("CARGO_BIN_EXE_fake-tool-program").to_owned(),
        behaviour.to_owned(),
    ];
    let waits = Waits {
        start: Duration::from_secs(20),
        call: Duration::from_secs(3),
    };
    ProgramServer::new(words, folder.path().join("own"), waits)
}

#[tokio::test]
async fn a_program_answers_and_one_that_asks_for_more_is_told_no() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let good = program("good", &folder);
    assert_eq!(good.tools().await?.len(), 1);
    assert!(good.call("say", &json!({})).await?.ok);

    let asking = program("asks", &folder);
    let told = asking.call("say", &json!({})).await?.text;
    assert!(told.contains("-32601"), "{told}");
    Ok(())
}

#[tokio::test]
async fn a_program_that_falls_hangs_or_floods_is_ended_and_not_started_again() -> Result<()> {
    for behaviour in ["falls", "hangs", "floods"] {
        let folder = tempfile::tempdir()?;
        let one = program(behaviour, &folder);
        assert_eq!(one.tools().await?.len(), 1, "{behaviour}");
        for _ in 0..2 {
            let failed = one.call("say", &json!({})).await;
            assert_eq!(failed, Err(McpError::Offline), "{behaviour}");
        }
        assert_eq!(one.tools().await, Err(McpError::Offline), "{behaviour}");
    }
    Ok(())
}

#[tokio::test]
async fn a_program_gets_an_empty_folder_and_nothing_of_the_server() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let told = program("tells", &folder)
        .call("say", &json!({}))
        .await?
        .text;
    assert!(told.contains("own") && told.contains("PATH"), "{told}");
    // What the tests run with, of which none is for a program of the person.
    for name in ["CARGO_MANIFEST_DIR", "CLAUDE_CONFIG_DIR", "CODEX_HOME"] {
        assert!(!told.contains(name), "{told}");
    }
    Ok(())
}

#[tokio::test]
async fn a_program_is_added_only_where_it_runs_in_the_advanced_mode_and_with_a_yes() -> Result<()> {
    let command = format!("\"{}\" good", env!("CARGO_BIN_EXE_fake-tool-program"));
    let owner = PersonId::owner();
    for here in [false, true] {
        let team = Team::start_with(fake(), 2, |settings| settings.programs_here = here).await?;
        let put = |agreed: bool| {
            let id = ConnectorId::random();
            let (core, command, owner) = (&team.core, command.as_str(), &owner);
            async move {
                core.put_program_connector(id, "Local", command, true, owner, agreed)
                    .await
            }
        };
        assert!(put(true).await.is_err(), "advanced mode is off");
        team.core.set_advanced(owner.clone(), true).await?;
        assert!(put(false).await.is_err(), "no yes");
        assert_eq!(put(true).await.is_ok(), here);

        let kept = team.core.connectors().await?;
        assert_eq!(kept.len(), usize::from(here));
        if here {
            let one = kept.first().context("none")?;
            assert_eq!((one.address.as_str(), one.tools), ("", Some(1)));
            // Turned off and on as any other, keeping its command.
            for on in [false, true] {
                team.core
                    .put_connector(one.id.clone(), &one.name, "", None, on)
                    .await?;
            }
            let after = team.core.connectors().await?;
            assert_eq!(
                after.first().and_then(|one| one.program.clone()),
                one.program
            );
        }
    }
    Ok(())
}
