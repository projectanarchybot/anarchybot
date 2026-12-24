-- Flows widen: steps that begin at once, going back to be corrected, a deadline, trying again,
-- versions and one run for each item of a list.

ALTER TABLE flows ADD COLUMN retries INTEGER NOT NULL DEFAULT 0;
-- A step that still fails is handed to another bot, instead of only asking the person.
ALTER TABLE flows ADD COLUMN hand INTEGER NOT NULL DEFAULT 0;

-- `{"to": position, "times": n}` and `{"minutes": n, "then": "remind" | "hand" | "tell"}`.
ALTER TABLE flow_steps ADD COLUMN back TEXT;
ALTER TABLE flow_steps ADD COLUMN deadline TEXT;

ALTER TABLE flow_run_steps ADD COLUMN back TEXT;
ALTER TABLE flow_run_steps ADD COLUMN deadline TEXT;
-- `wait`, `on`, `done`, `off` (no way reaches it), `failed` or `stopped`.
ALTER TABLE flow_run_steps ADD COLUMN state TEXT NOT NULL DEFAULT 'wait';
-- Times it sent back, which going back again never forgets.
ALTER TABLE flow_run_steps ADD COLUMN backs INTEGER NOT NULL DEFAULT 0;
-- What its bot says is wrong with what it received, until that is acted on.
ALTER TABLE flow_run_steps ADD COLUMN wrong TEXT;
-- What was wrong with what it delivered, and who said so, told when it is done again.
ALTER TABLE flow_run_steps ADD COLUMN returned TEXT;
ALTER TABLE flow_run_steps ADD COLUMN returned_by TEXT;
-- Times it was tried again by itself, and whether it was handed to another bot.
ALTER TABLE flow_run_steps ADD COLUMN tries INTEGER NOT NULL DEFAULT 0;
ALTER TABLE flow_run_steps ADD COLUMN handed INTEGER NOT NULL DEFAULT 0;
ALTER TABLE flow_run_steps ADD COLUMN entered_at INTEGER;
-- The last turn there was when it was entered: only the ones after it are of this time.
ALTER TABLE flow_run_steps ADD COLUMN since INTEGER NOT NULL DEFAULT 0;
-- Time given on top of the deadline, and when it was found past it.
ALTER TABLE flow_run_steps ADD COLUMN extra INTEGER NOT NULL DEFAULT 0;
ALTER TABLE flow_run_steps ADD COLUMN late_at INTEGER;

UPDATE flow_run_steps SET state = CASE
        WHEN r.state = 'running' AND flow_run_steps.position = r.step THEN 'on'
        WHEN EXISTS (SELECT 1 FROM turns t WHERE t.run = r.id
            AND t.run_step = flow_run_steps.position AND t.state = 'done') THEN 'done'
        WHEN r.state = 'running' AND flow_run_steps.position > r.step THEN 'wait'
        ELSE 'off' END
    FROM flow_runs r WHERE r.id = flow_run_steps.run_id;

ALTER TABLE flow_runs ADD COLUMN retries INTEGER NOT NULL DEFAULT 0;
ALTER TABLE flow_runs ADD COLUMN hand INTEGER NOT NULL DEFAULT 0;
-- The list whose item this run is of.
ALTER TABLE flow_runs ADD COLUMN batch TEXT;
-- Why a bot gave up on the item of its run.
ALTER TABLE flow_runs ADD COLUMN why TEXT;
-- Since when the person holds it: what they hold does not count against a deadline.
ALTER TABLE flow_runs ADD COLUMN held_at INTEGER;

CREATE INDEX flow_runs_going ON flow_runs (state) WHERE state = 'running';
CREATE INDEX flow_runs_by_batch ON flow_runs (batch) WHERE batch IS NOT NULL;

-- Whether it did anything that may not be done twice: sent, paid, bought or changed something.
ALTER TABLE turns ADD COLUMN touched INTEGER NOT NULL DEFAULT 0;

-- Two bots of one run may answer side by side in its conversation.
DROP INDEX turns_speaking;
CREATE UNIQUE INDEX turns_speaking ON turns (conversation_id)
    WHERE state = 'running' AND aside = 0 AND run IS NULL;

-- A flow as each save left it. `plan` is JSON of its name, steps and what is done on a failure.
CREATE TABLE flow_versions (
    flow_id TEXT NOT NULL REFERENCES flows (id) ON DELETE CASCADE,
    number INTEGER NOT NULL,
    at INTEGER NOT NULL,
    -- NULL for what was there before versions were kept.
    person_id TEXT,
    plan TEXT NOT NULL,
    PRIMARY KEY (flow_id, number)
) STRICT, WITHOUT ROWID;

-- A flow done once for each item of a list, at most a few at a time.
CREATE TABLE flow_batches (
    id TEXT PRIMARY KEY,
    flow_id TEXT NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    person_id TEXT NOT NULL,
    -- What the list is called.
    name TEXT NOT NULL,
    -- The steps as they were when it began, as a version keeps them.
    plan TEXT NOT NULL,
    at_once INTEGER NOT NULL,
    -- The first item goes alone, and the person is shown it before the others.
    first_alone INTEGER NOT NULL,
    state TEXT NOT NULL,
    -- Whether the person was told of how it stands.
    told INTEGER NOT NULL DEFAULT 1,
    started_at INTEGER NOT NULL,
    ended_at INTEGER
) STRICT;

CREATE INDEX flow_batches_going ON flow_batches (project_id, started_at);

CREATE TABLE flow_batch_items (
    batch_id TEXT NOT NULL REFERENCES flow_batches (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    label TEXT NOT NULL,
    text TEXT NOT NULL,
    -- The row of a table it was read from, which may be gone when its time comes.
    table_id TEXT,
    row_id INTEGER,
    run_id TEXT REFERENCES flow_runs (id) ON DELETE SET NULL,
    conversation_id TEXT,
    state TEXT NOT NULL,
    why TEXT,
    started_at INTEGER,
    ended_at INTEGER,
    PRIMARY KEY (batch_id, position)
) STRICT, WITHOUT ROWID;
