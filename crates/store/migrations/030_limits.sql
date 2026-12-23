-- Limits of the accounts: the part kept for the person, a limit of spending a day, the spare
-- engine, and where the use went.

ALTER TABLE settings ADD COLUMN limit_day_usd REAL;
-- The part of every usage limit that only the conversations of the person may use.
ALTER TABLE settings ADD COLUMN kept_percent INTEGER NOT NULL DEFAULT 0;
-- What answers when the provider of the first one fails: both or neither.
ALTER TABLE settings ADD COLUMN spare_engine TEXT;
ALTER TABLE settings ADD COLUMN spare_model TEXT;

-- Until when nothing that was not asked by the person starts with this account.
ALTER TABLE accounts ADD COLUMN held_until INTEGER;

-- Of a routine or an automation, not of a message of the person.
ALTER TABLE turns ADD COLUMN unattended INTEGER NOT NULL DEFAULT 0;
-- The spare engine answered it.
ALTER TABLE turns ADD COLUMN spare INTEGER NOT NULL DEFAULT 0;

UPDATE turns SET unattended = 1 WHERE seen IS NOT NULL AND (
    SELECT routine IS NOT NULL OR automation IS NOT NULL FROM messages m
    WHERE m.conversation_id = turns.conversation_id AND m.agent_id IS NULL AND m.seq <= turns.seen
    ORDER BY m.seq DESC LIMIT 1);
