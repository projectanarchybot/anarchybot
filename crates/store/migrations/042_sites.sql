-- What the server fills into pages for a person and never tells a bot: the passwords of sites,
-- a card without its code, and the plain details put in forms. Each person has their own.

CREATE TABLE site_passwords (
    id TEXT PRIMARY KEY NOT NULL,
    owner TEXT NOT NULL,
    -- Scheme, host without "www." and port, as the browser writes the origin of a page.
    site TEXT NOT NULL,
    user TEXT NOT NULL,
    nonce BLOB NOT NULL,
    value BLOB NOT NULL,
    changed_at INTEGER NOT NULL,
    UNIQUE (owner, site, user)
) STRICT, WITHOUT ROWID;

-- Who of the bots may use each.
CREATE TABLE site_password_agents (
    password_id TEXT NOT NULL REFERENCES site_passwords (id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL REFERENCES agents (id) ON DELETE CASCADE,
    PRIMARY KEY (password_id, agent_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE cards (
    owner TEXT PRIMARY KEY NOT NULL,
    holder TEXT NOT NULL,
    -- As MM/YY.
    expiry TEXT NOT NULL,
    -- The last four digits, which may be shown.
    tail TEXT NOT NULL,
    nonce BLOB NOT NULL,
    -- The whole number. The code on the back is never kept.
    value BLOB NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE personal_data (
    owner TEXT PRIMARY KEY NOT NULL,
    -- JSON of the plain fields.
    data TEXT NOT NULL
) STRICT, WITHOUT ROWID;

-- The sites a person already let a bot fill their details in.
CREATE TABLE personal_data_sites (
    owner TEXT NOT NULL,
    site TEXT NOT NULL,
    PRIMARY KEY (owner, site)
) STRICT, WITHOUT ROWID;

CREATE TRIGGER sites_without_person AFTER UPDATE OF removed_at ON people
WHEN new.removed_at IS NOT NULL
BEGIN
    DELETE FROM site_passwords WHERE owner = new.id;
    DELETE FROM cards WHERE owner = new.id;
    DELETE FROM personal_data WHERE owner = new.id;
    DELETE FROM personal_data_sites WHERE owner = new.id;
END;
