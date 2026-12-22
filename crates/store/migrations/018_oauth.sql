-- What a connector that signs in with OAuth keeps: the client it registered and the tokens, sealed
-- by the vault.

CREATE TABLE connector_logins (
    connector_id TEXT PRIMARY KEY REFERENCES connectors (id) ON DELETE CASCADE,
    nonce BLOB NOT NULL,
    value BLOB NOT NULL,
    -- Whether it holds tokens, for what the screen shows without opening it.
    signed_in INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
