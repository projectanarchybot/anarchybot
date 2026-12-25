-- What a use that spends says it costs: NULL for one that spends nothing, empty when its app does
-- not say.
ALTER TABLE approvals ADD COLUMN cost TEXT;

-- The part of a limit left, in percent, from which the next message is answered by the spare. 0:
-- only when the first one fails.
ALTER TABLE settings ADD COLUMN spare_at INTEGER NOT NULL DEFAULT 0;
-- Until when this account has that little left.
ALTER TABLE accounts ADD COLUMN low_until INTEGER;

-- The copy of the backup kept elsewhere too, and the copies another server sends here. One row.
CREATE TABLE elsewhere (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    sends INTEGER NOT NULL DEFAULT 0,
    -- 'server' or 'bucket'.
    kind TEXT NOT NULL DEFAULT 'server',
    address TEXT NOT NULL DEFAULT '',
    region TEXT NOT NULL DEFAULT '',
    access_key TEXT NOT NULL DEFAULT '',
    -- What proves who asks there, and what the copies are locked with: sealed by the vault.
    secret BLOB,
    secret_nonce BLOB,
    locked_with BLOB,
    locked_with_nonce BLOB,
    sent_at INTEGER,
    sent_bytes INTEGER,
    failed INTEGER NOT NULL DEFAULT 0,
    -- The hash of the key another server sends its copies here with. NULL: none is taken.
    takes BLOB
) STRICT;

INSERT INTO elsewhere (id) VALUES (1);
