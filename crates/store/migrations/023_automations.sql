-- Automations: when something happens, a bot acts. What one does is a run of a flow, with its
-- steps and the yes in between. Events are noted here by the change that causes them, and fired
-- afterwards, so that a server that goes down neither loses one nor does it twice.

-- The name of the automation that wrote a message in the place of the person.
ALTER TABLE messages ADD COLUMN automation TEXT;

-- What a run of an automation is held to: NULL for a flow of the person. `condition` is the
-- sentence the first step judges before doing anything.
ALTER TABLE flow_runs ADD COLUMN guard TEXT;
ALTER TABLE flow_runs ADD COLUMN condition TEXT;

CREATE TABLE automations (
    id TEXT PRIMARY KEY,
    -- Whom it acts for.
    person_id TEXT NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    event TEXT NOT NULL,
    -- JSON of what the event must carry, by name.
    fields TEXT NOT NULL,
    -- JSON of what else has to be so.
    only_if TEXT,
    -- JSON of the steps, as those of a flow.
    steps TEXT NOT NULL,
    ask TEXT NOT NULL,
    enabled INTEGER NOT NULL,
    -- A bot proposed it and the person has not turned it on.
    proposed INTEGER NOT NULL,
    off_reason TEXT,
    -- Where it was proposed.
    conversation_id TEXT REFERENCES conversations (id),
    times INTEGER NOT NULL DEFAULT 0,
    last_at INTEGER,
    secret_nonce BLOB,
    secret BLOB,
    created_at INTEGER NOT NULL,
    -- When it was last turned on: what was due before is not told.
    since INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX automations_by_event ON automations (event) WHERE enabled;

CREATE TABLE automation_runs (
    seq INTEGER PRIMARY KEY,
    automation TEXT NOT NULL REFERENCES automations (id) ON DELETE CASCADE,
    at INTEGER NOT NULL,
    state TEXT NOT NULL,
    -- JSON of what happened.
    data TEXT NOT NULL,
    -- JSON of the automations that led here, this one last: none of them is fired again.
    chain TEXT NOT NULL,
    -- What tells one event from another, when it must fire only once.
    key TEXT,
    conversation_id TEXT REFERENCES conversations (id),
    message TEXT,
    run TEXT
) STRICT;

CREATE UNIQUE INDEX automation_runs_once ON automation_runs (automation, key)
    WHERE key IS NOT NULL;
CREATE INDEX automation_runs_by_automation ON automation_runs (automation, seq);
CREATE INDEX automation_runs_pending ON automation_runs (seq) WHERE state = 'pending';
CREATE INDEX automation_runs_skipped ON automation_runs (conversation_id)
    WHERE state = 'skipped' AND conversation_id IS NOT NULL;
CREATE INDEX automation_runs_by_run ON automation_runs (run) WHERE run IS NOT NULL;
CREATE INDEX automation_runs_by_conversation ON automation_runs (conversation_id)
    WHERE conversation_id IS NOT NULL;

CREATE TRIGGER automation_run_ended AFTER UPDATE OF state ON flow_runs
WHEN new.guard IS NOT NULL AND new.state <> 'running' BEGIN
    UPDATE automation_runs SET state = new.state WHERE run = new.id AND state = 'running';
END;

CREATE TRIGGER automation_run_gone AFTER DELETE ON flow_runs WHEN old.guard IS NOT NULL BEGIN
    UPDATE automation_runs SET state = 'stopped' WHERE run = old.id AND state = 'running';
END;
