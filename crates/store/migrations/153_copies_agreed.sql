-- Copies between two servers of the same person, which agree by themselves through the account.
-- `to_*` is the server copies are sent to: its name, what the person calls it and the key it
-- showed the first time. `from_*` is the server whose copies are kept here, and `from_locked`
-- what they are locked with, sealed, so that both keep it.
ALTER TABLE elsewhere ADD COLUMN to_name TEXT NOT NULL DEFAULT '';
ALTER TABLE elsewhere ADD COLUMN to_label TEXT NOT NULL DEFAULT '';
ALTER TABLE elsewhere ADD COLUMN to_key TEXT NOT NULL DEFAULT '';
ALTER TABLE elsewhere ADD COLUMN from_key TEXT NOT NULL DEFAULT '';
ALTER TABLE elsewhere ADD COLUMN from_label TEXT NOT NULL DEFAULT '';
ALTER TABLE elsewhere ADD COLUMN from_locked BLOB;
ALTER TABLE elsewhere ADD COLUMN from_locked_nonce BLOB;
