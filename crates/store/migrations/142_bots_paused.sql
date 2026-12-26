-- Since when every bot is paused. NULL while they work.
ALTER TABLE settings ADD COLUMN bots_paused_at INTEGER;
