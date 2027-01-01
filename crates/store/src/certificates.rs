//! The digital certificates of the people, which arrive here already encrypted.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::{
    AgentId, CertificateId, ConversationId, PersonId, Sealed, Store, StoreError, items,
    secrets::{grant, granted_to},
};

const DAY: i64 = 24 * 60 * 60 * 1000;

/// A certificate, without its key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Certificate {
    pub id: CertificateId,
    pub name: String,
    /// `person`, `company` or `other`.
    pub holder: String,
    /// Already partly covered, empty when the certificate tells none.
    pub number: String,
    pub until: i64,
    /// Who of the bots may ask to use it.
    pub agent_ids: Vec<AgentId>,
    /// The last entry it was used for. Not read when saving.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub used: Option<CertificateUse>,
}

/// One entry a yes let in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CertificateUse {
    pub at: i64,
    pub site: String,
    /// Absent once the bot is gone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bot: Option<String>,
}

/// One certificate with its key as sealed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertificateSecret {
    pub id: CertificateId,
    pub name: String,
    pub holder: String,
    pub until: i64,
    pub sealed: Sealed,
}

/// One that is near its end, to tell its person once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertificateEnding {
    pub owner: PersonId,
    pub name: String,
    /// How many days it was found to have left, at most: 30 or 7.
    pub days: u32,
}

fn certificate_of(row: &Row<'_>) -> rusqlite::Result<Certificate> {
    Ok(Certificate {
        id: row.get(0)?,
        name: row.get(1)?,
        holder: row.get(2)?,
        number: row.get(3)?,
        until: row.get(4)?,
        agent_ids: Vec::new(),
        used: row
            .get::<_, Option<i64>>(5)?
            .map(|at| {
                Ok::<_, rusqlite::Error>(CertificateUse {
                    at,
                    site: row.get(6)?,
                    bot: row.get(7)?,
                })
            })
            .transpose()?,
    })
}

impl Store {
    /// The certificates of a person, each with its last use. Removed bots are left out.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn certificates(&self, owner: PersonId) -> Result<Vec<Certificate>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT s.certificate_id, s.agent_id FROM certificate_agents s
                JOIN certificates c ON c.id = s.certificate_id AND c.owner = ?1
                JOIN agents a ON a.id = s.agent_id AND a.removed_at IS NULL
                ORDER BY a.created_at, a.id";
            let mut allowed = granted_to::<CertificateId>(connection, sql, [&owner])?;
            let sql = "SELECT c.id, c.name, c.holder, c.number, c.until, u.at, u.site, a.name
                FROM certificates c
                LEFT JOIN certificate_uses u ON u.rowid = (SELECT rowid FROM certificate_uses
                    WHERE certificate_id = c.id ORDER BY at DESC LIMIT 1)
                LEFT JOIN agents a ON a.id = u.agent_id AND a.removed_at IS NULL
                WHERE c.owner = ?1 ORDER BY c.changed_at, c.id";
            let mut query = connection.prepare_cached(sql)?;
            let certificates = query.query_map([&owner], certificate_of)?;
            certificates
                .map(|found| {
                    let mut certificate = found?;
                    certificate.agent_ids = allowed.remove(&certificate.id).unwrap_or_default();
                    Ok(certificate)
                })
                .collect()
        })
        .await
    }

    /// The certificate a bot may ask to use for a person: of a person or of a company when
    /// `holder` says which, and else the one changed last.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn certificate_secret(
        &self,
        owner: PersonId,
        agent_id: AgentId,
        holder: Option<String>,
    ) -> Result<Option<CertificateSecret>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT c.id, c.name, c.holder, c.until, c.nonce, c.value FROM certificates c
                JOIN certificate_agents a ON a.certificate_id = c.id AND a.agent_id = ?2
                WHERE c.owner = ?1 AND (?3 IS NULL OR c.holder = ?3)
                ORDER BY c.changed_at DESC, c.id LIMIT 1";
            let mut query = connection.prepare_cached(sql)?;
            let found = query.query_row(params![owner, agent_id, holder], |row| {
                Ok(CertificateSecret {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    holder: row.get(2)?,
                    until: row.get(3)?,
                    sealed: Sealed {
                        nonce: row.get(4)?,
                        value: row.get(5)?,
                        tail: String::new(),
                    },
                })
            });
            Ok(found.optional()?)
        })
        .await
    }

    /// Keeps a certificate of a person, or changes who may use the one kept: without `value`,
    /// what the file told stays too. A bot that is not named keeps no right to it.
    ///
    /// # Errors
    ///
    /// Fails when a new one comes without a value, or a bot does not exist.
    pub async fn put_certificate(
        &self,
        owner: PersonId,
        certificate: Certificate,
        value: Option<Sealed>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let Certificate {
                id,
                name,
                holder,
                number,
                until,
                agent_ids,
                used: _,
            } = certificate;
            let changed = match value {
                Some(Sealed { nonce, value, .. }) => {
                    let sql = "INSERT INTO certificates
                        (id, owner, name, holder, number, until, nonce, value, changed_at)
                        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) ON CONFLICT (id) DO UPDATE
                        SET name = ?3, holder = ?4, number = ?5, until = ?6, nonce = ?7,
                            value = ?8, changed_at = ?9, warned = 0
                        WHERE owner = ?2";
                    let row = params![id, owner, name, holder, number, until, nonce, value, at];
                    connection.execute(sql, row)?
                }
                None => {
                    let sql = "UPDATE certificates SET changed_at = ?3
                        WHERE id = ?1 AND owner = ?2";
                    connection.execute(sql, params![id, owner, at])?
                }
            };
            // One of another person is as one that does not exist.
            if changed == 0 {
                return Err(StoreError::NotFound("certificate"));
            }
            let sql = "DELETE FROM certificate_agents WHERE certificate_id = ?1
                AND agent_id NOT IN (SELECT value FROM json_each(?2))";
            connection.execute(sql, params![id, items::written(&agent_ids)])?;
            let sql = "INSERT OR IGNORE INTO certificate_agents (certificate_id, agent_id)
                VALUES (?1, ?2)";
            grant(connection, sql, &id, &agent_ids)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_certificate(
        &self,
        owner: PersonId,
        id: CertificateId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM certificates WHERE id = ?1 AND owner = ?2";
            connection.execute(sql, params![id, owner])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Notes that an entry was let in with a certificate.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn certificate_used(
        &self,
        id: CertificateId,
        agent_id: AgentId,
        conversation_id: ConversationId,
        site: String,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO certificate_uses
                (certificate_id, at, agent_id, conversation_id, site)
                VALUES (?1, ?2, ?3, ?4, ?5)";
            connection.execute(sql, params![id, at, agent_id, conversation_id, site])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Those that reached 30 or 7 days from their end at `now` and were not told so, marked as
    /// told in the same step, so that none is told twice.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn certificates_ending(
        &self,
        now: i64,
    ) -> Result<Vec<CertificateEnding>, StoreError> {
        // Asked every minute: a server that keeps none never writes for it.
        let any = self.read(|connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM certificates)";
            Ok(connection.query_row(sql, [], |row| row.get::<_, bool>(0))?)
        });
        if !any.await? {
            return Ok(Vec::new());
        }
        let change = move |connection: &Connection| {
            let sql = "UPDATE certificates
                SET warned = CASE WHEN until - ?1 <= 7 * ?2 THEN 7 ELSE 30 END
                WHERE until > ?1 AND until - ?1 <= 30 * ?2
                    AND (warned = 0 OR warned = 30 AND until - ?1 <= 7 * ?2)
                RETURNING owner, name, warned";
            let mut query = connection.prepare_cached(sql)?;
            let found = query.query_map(params![now, DAY], |row| {
                Ok(CertificateEnding {
                    owner: row.get(0)?,
                    name: row.get(1)?,
                    days: row.get(2)?,
                })
            })?;
            Ok(found.collect::<Result<_, _>>()?)
        };
        self.writer.write(change).await
    }
}
