//! What the browser of the bots is signed in to, by the names of its sites and since when, and the
//! addresses each person opened in it. Nothing a cookie holds ever comes here.

use rusqlite::{Connection, params};

use crate::{PersonId, Store, StoreError};

/// A site one folder of the browser is signed in to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserLogin {
    pub profile: String,
    pub site: String,
    pub since: i64,
    pub used_at: i64,
}

/// The addresses kept for one person, the least opened leaving for a new one.
const MOST_ADDRESSES: i64 = 200;
/// Those offered while one writes.
const OFFERED: i64 = 50;

impl Store {
    /// Keeps what a folder is signed in to now. A site that is in `open` was used now, and one
    /// no longer signed in to is forgotten.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_browser_logins(
        &self,
        profile: String,
        sites: Vec<String>,
        open: Vec<String>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT site FROM browser_logins WHERE profile = ?1";
            let mut query = connection.prepare_cached(sql)?;
            let before = query.query_map([&profile], |row| row.get::<_, String>(0))?;
            for site in before.collect::<Result<Vec<_>, _>>()? {
                if !sites.contains(&site) {
                    let sql = "DELETE FROM browser_logins WHERE profile = ?1 AND site = ?2";
                    connection.execute(sql, params![profile, site])?;
                }
            }
            let sql = "INSERT INTO browser_logins (profile, site, since, used_at)
                VALUES (?1, ?2, ?3, ?3)
                ON CONFLICT (profile, site) DO UPDATE SET used_at = iif(?4, ?3, used_at)";
            for site in &sites {
                connection.execute(sql, params![profile, site, at, open.contains(site)])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Forgets all of a folder that was erased.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn forget_browser_logins(&self, profile: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM browser_logins WHERE profile = ?1";
            connection.execute(sql, [&profile])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// What these folders are signed in to, the latest used first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn browser_logins(
        &self,
        profiles: Vec<String>,
    ) -> Result<Vec<BrowserLogin>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT profile, site, since, used_at FROM browser_logins
                WHERE profile = ?1";
            let mut query = connection.prepare_cached(sql)?;
            let mut found = Vec::new();
            for profile in profiles {
                let logins = query.query_map([&profile], |row| {
                    Ok(BrowserLogin {
                        profile: row.get(0)?,
                        site: row.get(1)?,
                        since: row.get(2)?,
                        used_at: row.get(3)?,
                    })
                })?;
                for login in logins {
                    found.push(login?);
                }
            }
            found.sort_by(|a, b| b.used_at.cmp(&a.used_at).then_with(|| a.site.cmp(&b.site)));
            Ok(found)
        })
        .await
    }

    /// Notes an address a person opened.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn note_visit(
        &self,
        person: PersonId,
        address: String,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO browser_visits (person, address, times, at)
                VALUES (?1, ?2, 1, ?3)
                ON CONFLICT (person, address) DO UPDATE SET times = times + 1, at = ?3";
            connection.execute(sql, params![person, address, at])?;
            let sql = "DELETE FROM browser_visits WHERE person = ?1 AND address NOT IN
                (SELECT address FROM browser_visits WHERE person = ?1
                    ORDER BY at DESC LIMIT ?2)";
            connection.execute(sql, params![person, MOST_ADDRESSES])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The addresses a person opens most, to be offered while they write one.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn visits(&self, person: PersonId) -> Result<Vec<String>, StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            let sql = "SELECT address FROM browser_visits WHERE person = ?1
                ORDER BY times DESC, at DESC LIMIT ?2";
            let mut query = connection.prepare_cached(sql)?;
            let found = query.query_map(params![person, OFFERED], |row| row.get::<_, String>(0))?;
            let found = found.collect::<Result<Vec<_>, _>>()?;
            // One with something that is not to be read back is not offered at all.
            Ok(found
                .into_iter()
                .filter(|address| mask.apply(address) == address.as_str())
                .collect())
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};
    use tempfile::TempDir;

    use super::*;

    /// Catches a site kept after it was left, a list that grows without end and an address with a
    /// key offered again.
    #[tokio::test]
    async fn what_is_signed_in_and_opened_is_kept_only_as_it_stands() -> Result<()> {
        let folder = TempDir::new()?;
        let store = Store::open(&folder.path().join("team.db"))?;
        let sites = |names: &[&str]| {
            names
                .iter()
                .map(|one| (*one).to_owned())
                .collect::<Vec<_>>()
        };
        let nina = || "nina".to_owned();
        store
            .keep_browser_logins(nina(), sites(&["a.example", "b.example"]), Vec::new(), 1)
            .await?;
        store
            .keep_browser_logins(nina(), sites(&["b.example"]), sites(&["b.example"]), 9)
            .await?;
        let found = store.browser_logins(vec![nina()]).await?;
        let [one] = found.as_slice() else {
            anyhow::bail!("{found:?}");
        };
        ensure!(one.site == "b.example" && one.since == 1 && one.used_at == 9);
        store.forget_browser_logins(nina()).await?;
        ensure!(store.browser_logins(vec![nina()]).await?.is_empty());

        let owner = PersonId::owner();
        for at in 0..=MOST_ADDRESSES {
            let address = format!("s{at}.example");
            store.note_visit(owner.clone(), address, at).await?;
        }
        store
            .note_visit(owner.clone(), "s9.example".to_owned(), 999)
            .await?;
        let key = ["ghp_", "0123456789abcdefghijABCDEFGHIJ012345"].concat();
        let address = format!("loja.example/{key}");
        store.note_visit(owner.clone(), address, 1_000).await?;
        let offered = store.visits(owner).await?;
        ensure!(
            offered.first().is_some_and(|one| one == "s9.example"),
            "{offered:?}"
        );
        ensure!(
            !offered
                .iter()
                .any(|one| one.contains(&key) || one == "s0.example")
        );
        Ok(())
    }
}
