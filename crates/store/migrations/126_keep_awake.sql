-- Whether the person asked that the computer of the server does not sleep while it runs.
ALTER TABLE settings ADD COLUMN keep_awake INTEGER NOT NULL DEFAULT 0;
