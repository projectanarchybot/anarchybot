use rusqlite::Connection;

use crate::StoreError;

/// Never change one that was released: add another.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/001_start.sql"),
    include_str!("../migrations/002_permissions.sql"),
    include_str!("../migrations/003_accounts.sql"),
    include_str!("../migrations/004_files.sql"),
    include_str!("../migrations/005_connectors.sql"),
    include_str!("../migrations/006_loose_ends.sql"),
    include_str!("../migrations/007_search.sql"),
    include_str!("../migrations/008_routines.sql"),
    include_str!("../migrations/009_conversations.sql"),
    include_str!("../migrations/010_steering.sql"),
    include_str!("../migrations/011_memory.sql"),
    include_str!("../migrations/012_terminal.sql"),
    include_str!("../migrations/013_notices.sql"),
    include_str!("../migrations/014_team.sql"),
    include_str!("../migrations/015_accounts.sql"),
    include_str!("../migrations/016_skills.sql"),
    include_str!("../migrations/017_browser.sql"),
    include_str!("../migrations/018_oauth.sql"),
    include_str!("../migrations/019_people.sql"),
    include_str!("../migrations/020_flows.sql"),
    include_str!("../migrations/021_casa.sql"),
    include_str!("../migrations/022_items.sql"),
    include_str!("../migrations/023_automations.sql"),
    include_str!("../migrations/025_paths.sql"),
    include_str!("../migrations/026_calendar.sql"),
    include_str!("../migrations/029_limits.sql"),
];

/// The version this program writes, which is how many steps there are.
pub const VERSION: usize = MIGRATIONS.len();

/// Brings the database to the current version, one whole step at a time.
pub(crate) fn migrate(connection: &mut Connection) -> Result<(), StoreError> {
    migrate_to(connection, MIGRATIONS.len())
}

/// [`migrate`] up to some step, which tests need to make a database of an older program.
pub(crate) fn migrate_to(connection: &mut Connection, steps: usize) -> Result<(), StoreError> {
    let found = version(connection)?;
    known(found)?;
    for (version, script) in (1_u32..).zip(MIGRATIONS).take(steps).skip(found) {
        let transaction = connection.transaction()?;
        transaction.execute_batch(script)?;
        transaction.pragma_update(None, "user_version", version)?;
        transaction.commit()?;
    }
    Ok(())
}

/// A database of an older program, one that went through `steps`, with its `rows`, brought up to
/// date.
#[cfg(test)]
pub(crate) fn upgraded(steps: usize, rows: &str) -> Result<Connection, StoreError> {
    let mut connection = Connection::open_in_memory()?;
    migrate_to(&mut connection, steps)?;
    connection.execute_batch(rows)?;
    migrate(&mut connection)?;
    Ok(connection)
}

/// How many steps a database went through.
pub(crate) fn version(connection: &Connection) -> rusqlite::Result<usize> {
    connection
        .pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))
        .map(|version| version as usize)
}

/// Refuses a database that went through steps this program does not have.
pub(crate) fn known(found: usize) -> Result<(), StoreError> {
    let known = MIGRATIONS.len();
    if found > known {
        return Err(StoreError::Newer { found, known });
    }
    Ok(())
}
