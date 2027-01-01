-- Copies between two servers of the same person, which agree by themselves through the account.
-- `to_*` is the server copies are sent to: its name and what the person calls it. `from_*` is the
-- server whose copies are kept here, and `from_locked` what they are locked with, sealed, so that
-- both keep it.
ALTER TABLE elsewhere ADD COLUMN to_name TEXT NOT NULL DEFAULT '';
ALTER TABLE elsewhere ADD COLUMN to_label TEXT NOT NULL DEFAULT '';
ALTER TABLE elsewhere ADD COLUMN from_key TEXT NOT NULL DEFAULT '';
ALTER TABLE elsewhere ADD COLUMN from_label TEXT NOT NULL DEFAULT '';
ALTER TABLE elsewhere ADD COLUMN from_locked BLOB;
ALTER TABLE elsewhere ADD COLUMN from_locked_nonce BLOB;

-- The key each server of the account showed the first time copies were agreed with it, by its
-- name: another that takes the name is sent nothing, whatever was chosen in between.
CREATE TABLE copy_servers (
    name TEXT PRIMARY KEY,
    key TEXT NOT NULL
) STRICT;
