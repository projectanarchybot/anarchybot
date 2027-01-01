-- The digital certificates a person keeps: the key and those that vouch for it are sealed, and
-- neither the file nor its password is kept. Each person has their own.

CREATE TABLE certificates (
    id TEXT PRIMARY KEY NOT NULL,
    owner TEXT NOT NULL,
    -- The name it was issued to.
    name TEXT NOT NULL,
    -- 'person', 'company' or 'other'.
    holder TEXT NOT NULL,
    -- The number of who it was issued to, already partly covered.
    number TEXT NOT NULL,
    -- When it stops being good, in milliseconds.
    until INTEGER NOT NULL,
    nonce BLOB NOT NULL,
    value BLOB NOT NULL,
    -- The fewest days left the person was told of: 0 while none.
    warned INTEGER NOT NULL DEFAULT 0,
    changed_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX certificates_of_owner ON certificates (owner);

-- Who of the bots may ask to use each.
CREATE TABLE certificate_agents (
    certificate_id TEXT NOT NULL REFERENCES certificates (id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL REFERENCES agents (id) ON DELETE CASCADE,
    PRIMARY KEY (certificate_id, agent_id)
) STRICT, WITHOUT ROWID;

-- Each entry a yes let in with it.
CREATE TABLE certificate_uses (
    certificate_id TEXT NOT NULL REFERENCES certificates (id) ON DELETE CASCADE,
    at INTEGER NOT NULL,
    agent_id TEXT NOT NULL,
    conversation_id TEXT NOT NULL,
    site TEXT NOT NULL
) STRICT;

CREATE INDEX certificate_uses_of ON certificate_uses (certificate_id, at);

CREATE TRIGGER certificates_without_person AFTER UPDATE OF removed_at ON people
WHEN new.removed_at IS NOT NULL
BEGIN
    DELETE FROM certificates WHERE owner = new.id;
END;
