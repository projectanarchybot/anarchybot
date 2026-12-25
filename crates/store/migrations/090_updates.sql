-- When a new version of the program is taken and of which kind, chosen for the whole installation.
ALTER TABLE settings ADD COLUMN update_at_night INTEGER NOT NULL DEFAULT 0;
ALTER TABLE settings ADD COLUMN test_versions INTEGER NOT NULL DEFAULT 0;
