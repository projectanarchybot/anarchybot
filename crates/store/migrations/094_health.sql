-- Where a sign of life is sent, and the key, kept only as its digest, of the numbers told to a
-- program. Both are off until the owner turns them on.
ALTER TABLE settings ADD COLUMN away_address TEXT;
ALTER TABLE settings ADD COLUMN figures_key BLOB;
