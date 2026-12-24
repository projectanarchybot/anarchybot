-- Whether this server says once a day that it exists, the last time it did, and when it first
-- started, which a server prepared without the screen waits a day from.
ALTER TABLE settings ADD COLUMN usage_map INTEGER NOT NULL DEFAULT 1;
ALTER TABLE settings ADD COLUMN map_sent_at INTEGER;
ALTER TABLE settings ADD COLUMN map_since INTEGER;
