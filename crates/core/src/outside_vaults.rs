//! The logins of the password vaults a person set apart, as a page is filled with them: read when
//! a page asks for a sign-in, held a moment in memory, never written anywhere nor told to a bot.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::PathBuf,
    sync::{self, Arc, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use anarchy_browser::site_of_address;
use anarchy_store::{AgentId, PersonId, Registration};
use anarchy_tools::{VaultKey, VaultLogin, Vaults};
use sha2::{Digest, Sha256};
use tokio_util::sync::CancellationToken;
use zeroize::Zeroizing;

use crate::{
    Core, CoreError, Event, Inner, log,
    registrations::{Provider, Values, vault_refused},
    vault::{Secret, hex},
};

/// How long a login read for a page is held for it to be filled.
const HELD: Duration = Duration::from_secs(2 * 60);

/// One login of a vault on its way into a page.
pub(crate) struct OutsideLogin {
    /// Tells this login from any other, and nothing of what it is.
    pub(crate) which: String,
    pub(crate) user: String,
    pub(crate) password: Secret,
    pub(crate) code: Option<Secret>,
}

/// Who asks for which site.
type Asking = (PersonId, AgentId, String);

/// The longest name a vault is taken to have.
const LONGEST_NAME: usize = 200;

/// A sign-in on a maker's page that runs for a person, and how to give it up.
struct Entering {
    /// The page, once the program printed it.
    page: Option<String>,
    stop: CancellationToken,
}

pub(crate) struct OutsideVaults {
    programs: Vaults,
    /// Where each program keeps its session, apart from the ones the person uses.
    folder: PathBuf,
    read: sync::Mutex<HashMap<Asking, (Instant, Arc<OutsideLogin>)>>,
    /// The passwords a site refused, which are not written again.
    refused: sync::Mutex<HashSet<String>>,
    /// The steps of the clock whose code was written, as the database keeps them of our own.
    written: sync::Mutex<HashSet<(String, u64)>>,
    entering: sync::Mutex<HashMap<PersonId, Entering>>,
}

impl std::fmt::Debug for OutsideVaults {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OutsideVaults(..)")
    }
}

fn locked<T>(lock: &sync::Mutex<T>) -> MutexGuard<'_, T> {
    // Nothing done under these locks can panic.
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl OutsideVaults {
    pub(crate) fn new(programs: Option<PathBuf>, folder: PathBuf) -> Self {
        Self {
            programs: Vaults::new(programs, folder.join("programs")),
            folder,
            read: sync::Mutex::default(),
            refused: sync::Mutex::default(),
            written: sync::Mutex::default(),
            entering: sync::Mutex::default(),
        }
    }

    /// What was read says nothing of the vaults that are registered now.
    pub(crate) fn forget(&self) {
        locked(&self.read).clear();
    }

    pub(crate) fn refuse(&self, which: &str) {
        locked(&self.refused).insert(which.to_owned());
    }

    pub(crate) fn is_refused(&self, which: &str) -> bool {
        locked(&self.refused).contains(which)
    }

    /// Whether the code of this step may be written now, which it then was.
    pub(crate) fn claim(&self, which: &str, step: u64) -> bool {
        locked(&self.written).insert((which.to_owned(), step))
    }

    fn held(&self, asking: &Asking) -> Option<Arc<OutsideLogin>> {
        let mut read = locked(&self.read);
        read.retain(|_, (at, _)| at.elapsed() < HELD);
        read.get(asking).map(|(_, login)| Arc::clone(login))
    }

    fn folder_of(&self, provider: Provider, owner: Option<&PersonId>) -> PathBuf {
        let owner = owner.map_or_else(|| "house".to_owned(), ToString::to_string);
        self.folder.join(format!("{}-{owner}", provider.as_str()))
    }
}

/// What opens the vault of a provider, out of what was registered.
fn key(provider: Provider, values: &Values) -> Option<VaultKey<'_>> {
    let of = |name: &str| values.get(name).map(|value| value.as_str());
    Some(match provider {
        Provider::Onepassword => VaultKey::OnePassword {
            token: of("token")?,
        },
        Provider::Bitwarden => VaultKey::Bitwarden {
            client_id: of("clientId")?,
            client_secret: of("clientSecret")?,
            password: of("password")?,
        },
        Provider::Protonpass => VaultKey::ProtonPass {
            token: of("token")?,
        },
        _ => return None,
    })
}

impl Core {
    /// The page where `person` is entering a vault right now, when one is.
    #[must_use]
    pub fn vault_page(&self, person: &PersonId) -> Option<String> {
        let entering = locked(&self.inner.vaults.entering);
        entering.get(person).and_then(|one| one.page.clone())
    }
}

impl Inner {
    /// What is kept of a Proton Pass vault: the access its program makes once the person entered
    /// on Proton's page, out of the name of the vault and, where there is one, the second
    /// password of Pass, which is not kept.
    pub(crate) async fn proton_values(
        &self,
        person: &PersonId,
        mut given: BTreeMap<String, Secret>,
    ) -> Result<Values, CoreError> {
        let mut typed = |name: &str| {
            let one = given.remove(name);
            Zeroizing::new(one.map_or_else(String::new, |one| one.expose().trim().to_owned()))
        };
        let (vault, extra) = (typed("vaultName"), typed("extraPassword"));
        let odd = |text: &str| text.len() > LONGEST_NAME || text.chars().any(char::is_control);
        if vault.is_empty() || odd(&vault) || odd(&extra) {
            return Err(CoreError::Invalid("this registration cannot be used"));
        }
        let stop = self.stop.child_token();
        let entering = Entering {
            page: None,
            stop: stop.clone(),
        };
        // Asked again, the one of before is given up.
        if let Some(before) = locked(&self.vaults.entering).insert(person.clone(), entering) {
            before.stop.cancel();
        }
        let folder = self
            .vaults
            .folder
            .join(format!("protonpass-entry-{person}"));
        let page = |address: &str| {
            if let Some(one) = locked(&self.vaults.entering).get_mut(person) {
                one.page = Some(address.to_owned());
            }
            self.tell(Event::Connectors);
        };
        let made = tokio::select! {
            () = stop.cancelled() => return Err(CoreError::Invalid("this sign-in was given up")),
            made = self.vaults.programs.proton_access(&folder, &vault, &extra, page) => made,
        };
        locked(&self.vaults.entering).remove(person);
        self.tell(Event::Connectors);
        let token = made.map_err(vault_refused)?;
        Ok(Values::from([("token".to_owned(), token)]))
    }

    /// How many logins the vault just typed holds, which tries it.
    pub(crate) async fn vault_count(
        &self,
        provider: Provider,
        owner: Option<&PersonId>,
        values: &Values,
    ) -> Result<usize, CoreError> {
        let key = key(provider, values).ok_or(CoreError::Crypto)?;
        let folder = self.vaults.folder_of(provider, owner);
        let count = self.vaults.programs.count(key, &folder).await;
        count.map_err(vault_refused)
    }

    /// The vaults `agent` may use for `person`: theirs first, then the house's.
    async fn vaults_of(
        &self,
        person: &PersonId,
        agent: &AgentId,
    ) -> Result<Vec<(Provider, Registration)>, CoreError> {
        let mut kept: Vec<_> = self
            .store
            .registrations()
            .await?
            .into_iter()
            .filter(|one| one.owner.as_ref().is_none_or(|owner| owner == person))
            .filter(|one| one.agents.contains(agent))
            .filter_map(|one| {
                let provider = Provider::parse(&one.provider).filter(|one| one.is_vault())?;
                Some((provider, one))
            })
            .collect();
        kept.sort_by_key(|(_, one)| one.owner.is_none());
        Ok(kept)
    }

    /// The login whose item names `site`, in a vault given to `agent`. A vault that does not
    /// open is as one without it, and the person is asked as before.
    pub(crate) async fn outside_login(
        &self,
        person: &PersonId,
        agent: &AgentId,
        site: &str,
    ) -> Result<Option<Arc<OutsideLogin>>, CoreError> {
        let asking = (person.clone(), agent.clone(), site.to_owned());
        if let Some(login) = self.vaults.held(&asking) {
            return Ok(Some(login));
        }
        for (provider, kept) in self.vaults_of(person, agent).await? {
            let values = match self.registration_values(provider, &kept) {
                Ok(values) => values,
                Err(error) => {
                    log("could not open what opens a vault", &error);
                    continue;
                }
            };
            let Some(key) = key(provider, &values) else {
                continue;
            };
            let folder = self.vaults.folder_of(provider, kept.owner.as_ref());
            let wanted = |address: &str| site_of_address(address).as_deref() == Some(site);
            match self.vaults.programs.login(key, &folder, wanted).await {
                Ok(Some(login)) => {
                    let login = Arc::new(outside(site, login));
                    let held = (Instant::now(), Arc::clone(&login));
                    locked(&self.vaults.read).insert(asking, held);
                    return Ok(Some(login));
                }
                Ok(None) => {}
                Err(error) => log("could not read a vault", &error),
            }
        }
        Ok(None)
    }
}

/// The login as it is held, told apart by a print of it, never by what it is.
fn outside(site: &str, login: VaultLogin) -> OutsideLogin {
    let mut hash = Sha256::new();
    for part in [site, &login.user, &login.password] {
        hash.update(part.as_bytes());
        hash.update([0]);
    }
    OutsideLogin {
        which: hex(&hash.finalize()[..16]),
        user: login.user,
        password: Secret::new(login.password.to_string()),
        code: login.code.map(|code| Secret::new(code.to_string())),
    }
}
