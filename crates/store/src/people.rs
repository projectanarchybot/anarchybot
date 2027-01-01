//! The people who may use this server, and the invitations that wait for one.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{
    Browser, BrowserId, ConversationId, InvitationId, PersonId, Role, RoleId, Store, StoreError,
    audience, binned, browsers, chats, named_roles, reports_out, teamwork,
};

/// Invitations waiting at the same time.
const MOST_INVITATIONS: u32 = 20;

/// Someone who is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub id: PersonId,
    /// Empty while the owner has written none.
    pub name: String,
    pub role: Role,
    /// The role with a name they were given.
    pub role_id: Option<RoleId>,
    pub seen_at: i64,
}

/// What to call whoever wrote or answered, gone or not.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PersonName {
    pub id: PersonId,
    pub name: String,
}

/// When a person does not want to be disturbed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quiet {
    /// `HH:MM`
    pub from: String,
    /// `HH:MM`, of the next day when not after `from`.
    pub to: String,
    pub zone: String,
    /// The days it begins on: 1 is Monday.
    pub days: Vec<u8>,
}

/// What tells the time of one person.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PersonTime {
    /// The one they picked, or the one their browser says.
    pub zone: Option<String>,
    /// The one they picked. Absent follows the browser.
    pub fixed: Option<String>,
    pub quiet: Option<Quiet>,
    /// Until when everything is kept for later, in Unix milliseconds. It may be in the past.
    pub silent_until: Option<i64>,
}

/// A link waiting to be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invitation {
    pub id: InvitationId,
    pub label: String,
    pub role: Role,
    /// The one group a guest is invited to.
    pub conversation_id: Option<ConversationId>,
    pub ends_at: i64,
    /// How many it lets in: more than one is a link for several.
    pub places: u32,
    /// How many it already did.
    pub used: u32,
}

impl Store {
    /// The people a query of one column names.
    pub(crate) async fn people_of(&self, sql: &'static str) -> Result<Vec<PersonId>, StoreError> {
        self.read(move |connection| {
            Ok(connection
                .prepare_cached(sql)?
                .query_map([], |row| row.get(0))?
                .collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Everyone who ever entered, the owner first. Empty while the owner is the only one, when
    /// there is nobody to tell apart.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn person_names(&self) -> Result<Vec<PersonName>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT id, name FROM people
                WHERE EXISTS (SELECT 1 FROM people WHERE role <> 'owner')
                ORDER BY joined_at, id";
            let mut query = connection.prepare_cached(sql)?;
            let names = query.query_map([], |row| {
                Ok(PersonName {
                    id: row.get(0)?,
                    name: row.get(1)?,
                })
            })?;
            Ok(names.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Who is in, the owner first, and the invitations still good at `at`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn people(&self, at: i64) -> Result<(Vec<Person>, Vec<Invitation>), StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, name, iif(guest_of IS NULL, role, 'guest'), seen_at, role_id
                FROM people WHERE removed_at IS NULL ORDER BY joined_at, id";
            let people = connection
                .prepare_cached(sql)?
                .query_map([], |row| {
                    Ok(Person {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        role: row.get(2)?,
                        seen_at: row.get(3)?,
                        role_id: row.get(4)?,
                    })
                })?
                .collect::<Result<_, _>>()?;
            let sql = "SELECT id, label, iif(conversation_id IS NULL, role, 'guest'), ends_at,
                    places, used, conversation_id FROM invitations
                WHERE ends_at > ?1 ORDER BY ends_at, id";
            let invitations = connection
                .prepare_cached(sql)?
                .query_map([at], |row| {
                    Ok(Invitation {
                        id: row.get(0)?,
                        label: row.get(1)?,
                        role: row.get(2)?,
                        ends_at: row.get(3)?,
                        places: row.get(4)?,
                        used: row.get(5)?,
                        conversation_id: row.get(6)?,
                    })
                })?
                .collect::<Result<_, _>>()?;
            Ok((people, invitations))
        })
        .await
    }

    /// The one group a person is a guest of, when they are one.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn guest_of(&self, id: PersonId) -> Result<Option<ConversationId>, StoreError> {
        self.read(move |connection| Ok(guest_of(connection, &id)?))
            .await
    }

    /// Whether someone who is not of the house reads a conversation: what is done in it reaches
    /// nothing of anybody's.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn has_guest(&self, id: ConversationId) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM people
                WHERE guest_of = ?1 AND removed_at IS NULL)";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([&id], |row| row.get(0))?)
        })
        .await
    }

    /// Empty for someone who is not in.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn person_time(&self, id: PersonId) -> Result<PersonTime, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT zone, quiet, fixed_zone, silent_until FROM people
                WHERE id = ?1 AND removed_at IS NULL";
            let kept = connection
                .prepare_cached(sql)?
                .query_row([id], |row| {
                    let fixed: Option<String> = row.get(2)?;
                    let quiet: Option<String> = row.get(1)?;
                    // One that cannot be read is as none.
                    let quiet = quiet.and_then(|quiet| serde_json::from_str::<Quiet>(&quiet).ok());
                    Ok(PersonTime {
                        zone: fixed.clone().or(row.get(0)?),
                        // The hours of quiet are of the same clock.
                        quiet: quiet.map(|quiet| Quiet {
                            zone: fixed.clone().unwrap_or(quiet.zone),
                            ..quiet
                        }),
                        fixed,
                        silent_until: row.get(3)?,
                    })
                })
                .optional()?;
            Ok(kept.unwrap_or_default())
        })
        .await
    }

    /// Notes where a person is. Writes nothing when it did not change.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_zone(&self, id: PersonId, zone: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE people SET zone = ?2 WHERE id = ?1 AND zone IS NOT ?2";
            connection.prepare_cached(sql)?.execute(params![id, zone])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The zone a person picked, over the one of their browser. `None` follows the browser again.
    ///
    /// # Errors
    ///
    /// Fails when there is no such person, or the database cannot be written.
    pub async fn set_fixed_zone(
        &self,
        id: PersonId,
        zone: Option<String>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE people SET fixed_zone = ?2 WHERE id = ?1 AND removed_at IS NULL";
            found(connection.execute(sql, params![id, zone])?, "person")
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_quiet(&self, id: PersonId, quiet: Option<Quiet>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE people SET quiet = ?2 WHERE id = ?1 AND removed_at IS NULL";
            // Only maps with keys that are not text fail, and there are none here.
            let quiet = quiet.and_then(|quiet| serde_json::to_string(&quiet).ok());
            found(connection.execute(sql, params![id, quiet])?, "person")
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when there is no such person, or the database cannot be written.
    pub async fn set_silent_until(
        &self,
        id: PersonId,
        until: Option<i64>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE people SET silent_until = ?2 WHERE id = ?1 AND removed_at IS NULL";
            found(connection.execute(sql, params![id, until])?, "person")
        };
        self.writer.write(change).await
    }

    /// Keeps an invitation, and forgets the ones that ended before `at`.
    ///
    /// # Errors
    ///
    /// Fails when too many are waiting.
    pub async fn add_invitation(
        &self,
        invitation: Invitation,
        token_hash: [u8; 32],
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM invitations WHERE ends_at <= ?1", [at])?;
            let sql = "SELECT count(*) FROM invitations";
            let waiting: u32 = connection.query_row(sql, [], |row| row.get(0))?;
            if waiting >= MOST_INVITATIONS {
                return Err(StoreError::NoRoom("invitations"));
            }
            let sql = "INSERT INTO invitations
                    (id, label, role, token_hash, ends_at, places, conversation_id)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
            let Invitation {
                id,
                label,
                role,
                ends_at,
                places,
                used: _,
                conversation_id,
            } = invitation;
            // A guest is kept as a viewer of one group.
            let role = role.max(Role::Viewer);
            let kept = params![
                id,
                label,
                role,
                token_hash,
                ends_at,
                places,
                conversation_id
            ];
            connection.execute(sql, kept)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Gives an invitation still good at `at` another token, which ends the older link. One for a
    /// single person gets another end; one for several keeps the date it was given.
    ///
    /// # Errors
    ///
    /// Fails when there is no such invitation.
    pub async fn renew_invitation(
        &self,
        id: InvitationId,
        token_hash: [u8; 32],
        ends_at: i64,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE invitations
                SET token_hash = ?2, ends_at = iif(places > 1, ends_at, ?3)
                WHERE id = ?1 AND ends_at > ?4";
            let renewed = connection.execute(sql, params![id, token_hash, ends_at, at])?;
            found(renewed, "invitation")
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_invitation(&self, id: InvitationId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM invitations WHERE id = ?1", [id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Spends one place of the invitation with this token on a new person and their first
    /// browser, all or nothing. `false` when no invitation good at `at` has it: ended, full or
    /// unknown.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn accept_invitation(
        &self,
        invited: [u8; 32],
        name: String,
        token_hash: [u8; 32],
        browser: Browser,
        expired: i64,
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let at = browser.seen_at;
            // Writes go one at a time, so no two take the last place.
            let sql = "UPDATE invitations SET used = used + 1
                WHERE token_hash = ?1 AND ends_at > ?2 AND used < places AND NOT asks
                RETURNING role, conversation_id";
            let found: Option<(Role, Option<ConversationId>)> = connection
                .query_row(sql, params![invited, at], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })
                .optional()?;
            let Some((role, guest_of)) = found else {
                return Ok(false);
            };
            connection.execute("DELETE FROM invitations WHERE used >= places", [])?;
            let sql = "INSERT INTO people (id, name, role, joined_at, seen_at, guest_of)
                VALUES (?1, ?2, ?3, ?4, ?4, ?5)";
            let kept = params![browser.person_id, name, role, at, guest_of];
            connection.execute(sql, kept)?;
            browsers::add(connection, token_hash, &browser, expired)?;
            Ok(true)
        };
        self.writer.write(change).await
    }

    /// Changes what a person other than the owner may do: to `role`, or to what the role with a
    /// name `named` says. Returns the level they are held to and their browsers, whose tabs have
    /// to start again.
    ///
    /// # Errors
    ///
    /// Fails when there is no such person or role.
    pub async fn set_role(
        &self,
        id: PersonId,
        role: Role,
        named: Option<RoleId>,
    ) -> Result<(Role, Vec<BrowserId>), StoreError> {
        let change = move |connection: &Connection| {
            let (role, answers) = match &named {
                Some(named) => named_roles::level(connection, named)?,
                None => (role, true),
            };
            held_to(connection, &id, role, answers, named.as_ref())?;
            Ok((role, browsers::of(connection, &id)?))
        };
        self.writer.write(change).await
    }

    /// Takes a person other than the owner out: every browser of theirs ends, and with it what it
    /// was told through. Returns those browsers.
    ///
    /// # Errors
    ///
    /// Fails when there is no such person.
    pub async fn remove_person(&self, id: PersonId, at: i64) -> Result<Vec<BrowserId>, StoreError> {
        let change = move |connection: &Connection| take_out(connection, &id, at);
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn rename_person(&self, id: PersonId, name: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE people SET name = ?2 WHERE id = ?1 AND removed_at IS NULL";
            found(connection.execute(sql, params![id, name])?, "person")
        };
        self.writer.write(change).await
    }
}

pub(crate) fn guest_of(
    connection: &Connection,
    id: &PersonId,
) -> rusqlite::Result<Option<ConversationId>> {
    let sql = "SELECT guest_of FROM people WHERE id = ?1";
    let found = connection
        .prepare_cached(sql)?
        .query_row([id], |row| row.get(0))
        .optional()?;
    Ok(found.flatten())
}

/// Holds a person other than the owner to a role.
pub(crate) fn held_to(
    connection: &Connection,
    id: &PersonId,
    role: Role,
    answers: bool,
    named: Option<&RoleId>,
) -> Result<(), StoreError> {
    let sql = "UPDATE people SET role = ?2, answers = ?3, role_id = ?4
        WHERE id = ?1 AND role <> 'owner' AND removed_at IS NULL AND guest_of IS NULL";
    found(
        connection.execute(sql, params![id, role, answers, named])?,
        "person",
    )?;
    // Who only reads has nothing done in their name.
    if role == Role::Viewer {
        for sql in [
            "UPDATE automations SET enabled = 0 WHERE person_id = ?1",
            "UPDATE routines SET enabled = 0, next_at = NULL WHERE person_id = ?1",
            "UPDATE site_desks SET live = 0 WHERE person = ?1",
        ] {
            connection.execute(sql, [id])?;
        }
    }
    Ok(audience::turn_off_barred(connection)?)
}

/// What taking a person out does.
pub(crate) fn take_out(
    connection: &Connection,
    id: &PersonId,
    at: i64,
) -> Result<Vec<BrowserId>, StoreError> {
    let sql = "UPDATE people SET removed_at = ?2
        WHERE id = ?1 AND role <> 'owner' AND removed_at IS NULL";
    found(connection.execute(sql, params![id, at])?, "person")?;
    let ended = browsers::of(connection, id)?;
    connection.execute("DELETE FROM browsers WHERE person_id = ?1", [id])?;
    connection.execute("DELETE FROM automations WHERE person_id = ?1", [id])?;
    connection.execute("DELETE FROM places WHERE person_id = ?1", [id])?;
    connection.execute("DELETE FROM phone_notices WHERE person_id = ?1", [id])?;
    connection.execute("DELETE FROM list_folders WHERE person = ?1", [id])?;
    // What waited for them is approved by whoever may change the document.
    let sql = "UPDATE file_approvals SET approver = NULL WHERE approver = ?1";
    connection.execute(sql, [id])?;
    connection.execute("DELETE FROM event_log WHERE owner = ?1", [id])?;
    let sql = "UPDATE routines SET enabled = 0, next_at = NULL WHERE person_id = ?1";
    connection.execute(sql, [id])?;
    connection.execute("DELETE FROM calendar_sources WHERE person_id = ?1", [id])?;
    connection.execute("DELETE FROM calendar_feeds WHERE person_id = ?1", [id])?;
    // Its drafts, what it waited for and what it moved go with it.
    connection.execute("DELETE FROM mail_accounts WHERE person_id = ?1", [id])?;
    connection.execute("DELETE FROM mail_rules WHERE person_id = ?1", [id])?;
    let sql = "DELETE FROM free_busy WHERE owner_id = ?1 OR viewer_id = ?1";
    connection.execute(sql, [id])?;
    // And the access they gave to a password vault of theirs.
    connection.execute("DELETE FROM registrations WHERE owner = ?1", [id])?;
    connection.execute("DELETE FROM app_logins WHERE person_id = ?1", [id])?;
    // Nor do the apps it gave a key to go on asking.
    connection.execute("DELETE FROM app_keys WHERE person_id = ?1", [id])?;
    // Their own accounts of services, whose sign-ins were given back before.
    connection.execute("DELETE FROM connectors WHERE owner = ?1", [id])?;
    connection.execute("DELETE FROM backgrounds WHERE person = ?1", [id])?;
    connection.execute("DELETE FROM background_photos WHERE person = ?1", [id])?;
    connection.execute("DELETE FROM person_photos WHERE person = ?1", [id])?;
    connection.execute("DELETE FROM apart_answers WHERE person_id = ?1", [id])?;
    connection.execute("DELETE FROM attachments WHERE recorded ->> 'by' = ?1", [id])?;
    connection.execute("DELETE FROM read_marks WHERE person_id = ?1", [id])?;
    // Nobody answers for who left, and who left answers for nobody.
    connection.execute("DELETE FROM stand_ins WHERE person_id = ?1", [id])?;
    let sql = "UPDATE stand_ins SET delegate_id = NULL, accepted = 0 WHERE delegate_id = ?1";
    connection.execute(sql, [id])?;
    // What waited for them or was asked by them goes, and nobody is asked of what they wrote.
    for sql in [
        "DELETE FROM note_changes WHERE by_person = ?1
            OR note_id IN (SELECT id FROM memory_notes WHERE by_person = ?1)",
        "UPDATE memory_notes SET by_person = NULL WHERE by_person = ?1",
        "UPDATE group_facts SET changed_by = NULL, changed_to = NULL
            WHERE changed_by = ?1 OR person_id = ?1",
        "UPDATE agents SET carer = NULL WHERE carer = ?1",
        "DELETE FROM bot_trials WHERE person_id = ?1",
        "DELETE FROM bot_trial_rounds WHERE person_id = ?1",
        "DELETE FROM bot_offers WHERE person_id = ?1",
    ] {
        connection.execute(sql, [id])?;
    }
    connection.execute("DELETE FROM favourites WHERE person = ?1", [id])?;
    connection.execute("DELETE FROM scheduled WHERE person = ?1", [id])?;
    connection.execute("DELETE FROM ballots WHERE person = ?1", [id])?;
    connection.execute("DELETE FROM page_pictures WHERE person = ?1", [id])?;
    connection.execute("DELETE FROM corrected_summaries WHERE person = ?1", [id])?;
    connection.execute("DELETE FROM unread_notices WHERE person = ?1", [id])?;
    connection.execute("DELETE FROM first_steps_closed WHERE person = ?1", [id])?;
    connection.execute("DELETE FROM hidden_models WHERE person = ?1", [id])?;
    connection.execute("DELETE FROM item_people WHERE who = ?1", [id])?;
    let sql = "DELETE FROM deliveries WHERE who = ?1 AND approved IS NULL";
    connection.execute(sql, [id])?;
    connection.execute("DELETE FROM person_limits WHERE person = ?1", [id])?;
    teamwork::settle_teams(connection)?;
    chats::drop_chats(connection, "person_id = ?1", [id])?;
    for sql in [
        "DELETE FROM site_desks WHERE person = ?1",
        "DELETE FROM telegram_groups WHERE person = ?1",
        "DELETE FROM tells WHERE person = ?1",
        "DELETE FROM note_words WHERE rowid IN (SELECT id FROM note_files WHERE person = ?1)",
        "DELETE FROM note_folders WHERE person = ?1",
    ] {
        connection.execute(sql, [id])?;
    }
    reports_out::forget_of(connection, id)?;
    // What is theirs in the bin does not wait there: it goes now.
    binned::forget_person(connection, id)?;
    Ok(ended)
}

pub(crate) fn found(changed: usize, what: &'static str) -> Result<(), StoreError> {
    match changed {
        0 => Err(StoreError::NotFound(what)),
        _ => Ok(()),
    }
}
