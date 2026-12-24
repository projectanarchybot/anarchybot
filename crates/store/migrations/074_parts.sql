-- How urgent a task is, the parts of a task and what each waits for, and the deliveries the person
-- sent back.

-- 'low' (no hurry), 'normal' or 'urgent', which sort as the urgency does. A part has that of its task.
ALTER TABLE items ADD COLUMN priority TEXT NOT NULL DEFAULT 'normal';
-- The task this one is a part of. Parts have no parts of their own.
ALTER TABLE items ADD COLUMN parent TEXT;
-- The part it waits for.
ALTER TABLE items ADD COLUMN waits_for TEXT;
-- A part a bot suggested and the person has not taken yet.
ALTER TABLE items ADD COLUMN proposed INTEGER NOT NULL DEFAULT 0;
-- Of a task whose parts are being done: who began it, and in which project.
ALTER TABLE items ADD COLUMN run_by TEXT;
ALTER TABLE items ADD COLUMN run_in TEXT;

CREATE INDEX items_by_parent ON items (parent) WHERE parent IS NOT NULL;
CREATE INDEX items_by_delivery ON items (done_at) WHERE done_at IS NOT NULL AND stage IS NOT NULL;

-- A task that was done and was taken back to be done again: nothing else tells when.
CREATE TABLE redone (
    item TEXT NOT NULL,
    agent_id TEXT NOT NULL,
    -- Who the task belongs to. NULL: everybody's.
    owner TEXT,
    at INTEGER NOT NULL
) STRICT;

CREATE INDEX redone_by_time ON redone (at);
