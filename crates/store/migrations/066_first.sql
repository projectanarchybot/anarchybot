-- The server as it is first opened: what its owner prepares, and the first bot of each person.

-- The step the preparing is at, told to the owner. NULL once it is over, as it is on a server
-- that already had a bot or a second person.
ALTER TABLE settings ADD COLUMN preparing INTEGER DEFAULT 0;
UPDATE settings SET preparing = NULL
    WHERE EXISTS (SELECT 1 FROM agents) OR EXISTS (SELECT 1 FROM people WHERE role <> 'owner');

-- Whoever said they make their first bot later is not asked again.
ALTER TABLE preferences ADD COLUMN bot_later INTEGER NOT NULL DEFAULT 0;

-- Whether one copy of the data a day is kept.
ALTER TABLE settings ADD COLUMN daily_backup INTEGER NOT NULL DEFAULT 1;

-- Where the bots keep their files, when the owner chose a folder. NULL is the one of the server.
ALTER TABLE settings ADD COLUMN bots_folder TEXT;
