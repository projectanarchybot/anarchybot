-- Who may use this server. There is one owner: whoever enters with the code or the link of the
-- server, and so every browser there was before people.
CREATE TABLE people (
    id TEXT PRIMARY KEY,
    -- Empty while the owner has written none.
    name TEXT NOT NULL,
    role TEXT NOT NULL,
    joined_at INTEGER NOT NULL,
    seen_at INTEGER NOT NULL,
    -- A removed person keeps the row, so that what they wrote still says who wrote it.
    removed_at INTEGER
) STRICT, WITHOUT ROWID;

CREATE UNIQUE INDEX one_owner ON people (role) WHERE role = 'owner';

INSERT INTO people (id, name, role, joined_at, seen_at) VALUES ('owner', '', 'owner', 0, 0);

-- No reference to `people`: SQLite gives a referencing column no default but NULL, and no row of
-- that table is ever deleted.
ALTER TABLE browsers ADD COLUMN person_id TEXT NOT NULL DEFAULT 'owner';
-- Who wrote a message of a person, and who answered a request. NULL is the owner, and is all
-- there is while only one person ever entered.
ALTER TABLE messages ADD COLUMN person_id TEXT;
ALTER TABLE approvals ADD COLUMN person_id TEXT;

-- Waiting to be used, once. Only the hash of the token of the link is kept.
CREATE TABLE invitations (
    id TEXT PRIMARY KEY,
    -- A name or address to recognise it by. Nothing is sent to it.
    label TEXT NOT NULL,
    role TEXT NOT NULL,
    token_hash BLOB NOT NULL UNIQUE,
    ends_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
