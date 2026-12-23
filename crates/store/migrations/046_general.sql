-- What the whole installation chose about the pace of the bots and about its own program.

-- NULL is what the computer can take.
ALTER TABLE settings ADD COLUMN at_once INTEGER;
ALTER TABLE settings ADD COLUMN plan_first INTEGER NOT NULL DEFAULT 1;
ALTER TABLE settings ADD COLUMN learns INTEGER NOT NULL DEFAULT 1;
ALTER TABLE settings ADD COLUMN outside_on_touch INTEGER NOT NULL DEFAULT 1;
ALTER TABLE settings ADD COLUMN self_update INTEGER NOT NULL DEFAULT 1;
-- When a new version of the program was last looked for.
ALTER TABLE settings ADD COLUMN looked_at INTEGER;
-- What a bot has when nothing else was chosen for it, and what the last change of it replaced.
ALTER TABLE settings ADD COLUMN bot_default TEXT;
ALTER TABLE settings ADD COLUMN bot_default_undo TEXT;

-- The time zone a person picked. NULL follows their browser.
ALTER TABLE people ADD COLUMN fixed_zone TEXT;
