//! The computer of the server kept from sleeping, over a real socket, with one that is imitated.

use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

use anarchy_platform::{Hold, Power, Remedy};
use anarchy_server::Awake;
use tokio::time::sleep;

use super::*;

/// Often enough that a test does not wait for it.
const LOOK_EVERY: Duration = Duration::from_millis(20);

/// A computer whose battery and will are told by the test.
#[derive(Debug, Clone, Default)]
struct Imitated {
    battery: Arc<AtomicBool>,
    refuses: Arc<AtomicBool>,
    /// How many hold it now.
    holds: Arc<AtomicUsize>,
}

struct Held(Arc<AtomicUsize>);

impl Hold for Held {
    fn holds(&mut self) -> bool {
        true
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Power for Imitated {
    fn on_battery(&self) -> bool {
        self.battery.load(Ordering::SeqCst)
    }

    fn hold(&self) -> io::Result<Box<dyn Hold>> {
        if self.refuses.load(Ordering::SeqCst) {
            return Err(io::Error::other("Access denied"));
        }
        self.holds.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(Held(Arc::clone(&self.holds))))
    }

    fn remedy(&self) -> Option<Remedy> {
        Some(Remedy::Allow)
    }

    fn apply(&self) -> io::Result<()> {
        self.refuses.store(false, Ordering::SeqCst);
        Ok(())
    }
}

impl Imitated {
    async fn server(&self, folders: Folders) -> Result<Running> {
        let mut config = folders.config(PING_EVERY);
        config.awake = Some(Awake {
            power: Arc::new(self.clone()),
            every: LOOK_EVERY,
        });
        Running::configured(folders, config).await
    }

    /// Waits for the server to have looked again.
    async fn held_by(&self, many: usize) -> Result<()> {
        let looked = async {
            while self.holds.load(Ordering::SeqCst) != many {
                sleep(LOOK_EVERY).await;
            }
        };
        timeout(PATIENCE, looked)
            .await
            .with_context(|| format!("it was not held by {many}"))
    }
}

async fn said(tab: &mut Tab, command: Value) -> Result<Value> {
    Ok(tab.reply_to(command, "upkeep").await?["awake"].clone())
}

#[tokio::test]
async fn it_is_held_on_power_let_go_on_battery_and_kept_over_a_restart() -> Result<()> {
    let computer = Imitated::default();
    let running = computer.server(Folders::new()?).await?;
    let mut owner = running.tab().await?;
    let upkeep = json!({"type": "upkeep"});
    assert_eq!(said(&mut owner, upkeep.clone()).await?, "off");
    computer.held_by(0).await?;

    // Turning it on takes the code of the program, as starting with the computer does.
    let (_, reason) = owner
        .refusal(json!({"type": "setAwake", "on": true}))
        .await?;
    assert_eq!(reason, "wrongCode");
    let on = json!({"type": "setAwake", "on": true, "code": running.server.code()});
    assert_eq!(said(&mut owner, on).await?, "held");
    computer.held_by(1).await?;

    computer.battery.store(true, Ordering::SeqCst);
    computer.held_by(0).await?;
    assert_eq!(said(&mut owner, upkeep.clone()).await?, "battery");
    computer.battery.store(false, Ordering::SeqCst);
    computer.held_by(1).await?;

    running.server.shutdown().await;
    computer.held_by(0).await?;

    let again = computer.server(running.folders).await?;
    computer.held_by(1).await?;
    let mut owner = again.tab().await?;
    assert_eq!(said(&mut owner, upkeep.clone()).await?, "held");
    // From its own computer, turning it off asks nothing.
    let off = json!({"type": "setAwake", "on": false});
    assert_eq!(said(&mut owner, off).await?, "off");
    computer.held_by(0).await?;
    again.server.shutdown().await;
    Ok(())
}

/// A computer that refuses, its owner, and what turns the switch on.
async fn refusing() -> Result<(Imitated, Running, Tab, Value)> {
    let computer = Imitated::default();
    computer.refuses.store(true, Ordering::SeqCst);
    let running = computer.server(Folders::new()?).await?;
    let owner = running.tab().await?;
    let on = json!({"type": "setAwake", "on": true, "code": running.server.code()});
    Ok((computer, running, owner, on))
}

#[tokio::test]
async fn what_the_system_refuses_is_told() -> Result<()> {
    let (computer, running, mut owner, on) = refusing().await?;
    let upkeep = json!({"type": "upkeep"});

    assert_eq!(said(&mut owner, on.clone()).await?, "refused");
    // What was not taken is not left asked for.
    assert_eq!(said(&mut owner, upkeep.clone()).await?, "off");

    computer.refuses.store(false, Ordering::SeqCst);
    assert_eq!(said(&mut owner, on).await?, "held");
    // Refused later, when it is taken up again, what was asked stays.
    computer.battery.store(true, Ordering::SeqCst);
    computer.held_by(0).await?;
    computer.refuses.store(true, Ordering::SeqCst);
    computer.battery.store(false, Ordering::SeqCst);
    assert_eq!(said(&mut owner, upkeep.clone()).await?, "refused");
    computer.refuses.store(false, Ordering::SeqCst);
    computer.held_by(1).await?;
    running.server.shutdown().await;
    Ok(())
}

/// A refusal is answered by a button, and never by telling the person what to change.
#[tokio::test]
async fn what_was_refused_is_allowed_by_one_button() -> Result<()> {
    let (computer, running, mut owner, on) = refusing().await?;
    let refused = owner.reply_to(on, "upkeep").await?;
    assert_eq!(refused["awake"], "refused");
    assert_eq!(refused["awakeFix"], "allow");

    // The system asks the person in its own window, which is the proof: no code goes with it.
    let fix = json!({"type": "setAwake", "on": true, "fix": true});
    assert_eq!(said(&mut owner, fix).await?, "held");
    computer.held_by(1).await?;
    running.server.shutdown().await;
    Ok(())
}
