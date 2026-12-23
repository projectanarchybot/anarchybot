-- What is left for later: a return or a wait of a bot, what a routine does besides running, and
-- whom nobody has seen.

-- A return at a time (`watch` empty) or something awaited. Gone as soon as it fires, in the change
-- that puts the turn in line, so that it never fires twice.
CREATE TABLE waits (
    id TEXT PRIMARY KEY,
    person_id TEXT NOT NULL,
    conversation_id TEXT NOT NULL REFERENCES conversations (id),
    agent_id TEXT NOT NULL REFERENCES agents (id),
    -- The name of the condition, and what of.
    watch TEXT NOT NULL,
    target TEXT NOT NULL,
    note TEXT NOT NULL,
    -- What was there when asked, for what is told by change. NULL: taken at the next look.
    seen TEXT,
    -- When the clock looks at it next; 0 once what is ours changed.
    next_at INTEGER NOT NULL,
    ends_at INTEGER NOT NULL,
    -- How many more the turn it opens may make.
    marks INTEGER NOT NULL,
    created_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX waits_by_next ON waits (next_at);
CREATE INDEX waits_by_person ON waits (person_id, created_at);
CREATE INDEX waits_by_target ON waits (watch, target);

-- What a turn opened by one is told, and how many it may still make.
ALTER TABLE turns ADD COLUMN wake TEXT;
ALTER TABLE turns ADD COLUMN wake_marks INTEGER;
-- A run of a routine that found nothing to tell.
ALTER TABLE turns ADD COLUMN quiet INTEGER NOT NULL DEFAULT 0;

-- What is ours wakes by the change itself.
CREATE TRIGGER wait_item_done AFTER UPDATE OF done_at ON items
WHEN old.done_at IS NULL AND new.done_at IS NOT NULL BEGIN
    UPDATE waits SET next_at = 0 WHERE watch = 'item_done' AND target = new.id;
END;

CREATE TRIGGER wait_conversation_ended AFTER UPDATE OF state ON turns
WHEN new.state NOT IN ('queued', 'running', 'waiting', 'paused') AND NOT EXISTS (
    SELECT 1 FROM turns WHERE conversation_id = new.conversation_id
        AND state IN ('queued', 'running', 'waiting', 'paused')) BEGIN
    UPDATE waits SET next_at = 0
        WHERE watch = 'conversation_ended' AND target = new.conversation_id;
END;

-- A routine: its last day, whether it speaks only when there is news, what is checked before it
-- runs and what that was, the failures in a row, and whether nobody being there paused it.
ALTER TABLE routines ADD COLUMN ends_on TEXT;
ALTER TABLE routines ADD COLUMN only_news INTEGER NOT NULL DEFAULT 0;
ALTER TABLE routines ADD COLUMN check_first TEXT;
ALTER TABLE routines ADD COLUMN check_seen TEXT;
ALTER TABLE routines ADD COLUMN failures INTEGER NOT NULL DEFAULT 0;
ALTER TABLE routines ADD COLUMN rested INTEGER NOT NULL DEFAULT 0;

-- Runs that had nothing to tell: their messages are gone, and the history stays.
CREATE TABLE quiet_runs (
    routine_id TEXT NOT NULL REFERENCES routines (id) ON DELETE CASCADE,
    at INTEGER NOT NULL,
    conversation_id TEXT NOT NULL,
    message_id TEXT NOT NULL,
    took_ms INTEGER,
    cost_usd REAL
) STRICT;

CREATE INDEX quiet_runs_by_routine ON quiet_runs (routine_id, at);

-- Whom the person was asked about their routines, and where.
CREATE TABLE away (
    person_id TEXT PRIMARY KEY,
    asked_at INTEGER NOT NULL,
    -- The routines were paused for lack of an answer.
    rested INTEGER NOT NULL,
    conversation_id TEXT
) STRICT, WITHOUT ROWID;

-- The routine an automation takes the place of once the person turns it on.
ALTER TABLE automations ADD COLUMN replaces TEXT;

CREATE TRIGGER automation_replaces AFTER UPDATE OF enabled ON automations
WHEN new.enabled AND new.replaces IS NOT NULL BEGIN
    UPDATE routines SET enabled = 0, next_at = NULL WHERE id = new.replaces;
    UPDATE automations SET replaces = NULL WHERE id = new.id;
END;
