-- A bot a person is told everything of whatever the channels say, the subjects of suggestions a
-- person turned off (one bit each, ideas alone at first) and the subject of each suggestion.
ALTER TABLE mutes ADD COLUMN everything INTEGER NOT NULL DEFAULT 0;
ALTER TABLE offering ADD COLUMN topics_off INTEGER NOT NULL DEFAULT 8;
ALTER TABLE offers ADD COLUMN topic TEXT NOT NULL DEFAULT 'next';
