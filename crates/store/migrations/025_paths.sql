-- A flow becomes a path: each step says where it may lead, and one of the person has no bot.
-- `ways` is a JSON array of `{"to": position, "if": "..."}`, empty where the path ends. What
-- there was is a line, with one way after each step.

ALTER TABLE flows ADD COLUMN proposed INTEGER NOT NULL DEFAULT 0;

CREATE TABLE path_steps (
    flow_id TEXT NOT NULL REFERENCES flows (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    -- NULL for a step of the person.
    agent_id TEXT REFERENCES agents (id),
    task TEXT NOT NULL,
    wait INTEGER NOT NULL,
    title TEXT,
    ways TEXT NOT NULL,
    PRIMARY KEY (flow_id, position)
) STRICT, WITHOUT ROWID;

INSERT INTO path_steps (flow_id, position, agent_id, task, wait, ways)
SELECT flow_id, position, agent_id, task, wait,
    CASE WHEN EXISTS (SELECT 1 FROM flow_steps n
            WHERE n.flow_id = s.flow_id AND n.position = s.position + 1)
        THEN json_array(json_object('to', position + 1)) ELSE '[]' END
FROM flow_steps s;

DROP TABLE flow_steps;
ALTER TABLE path_steps RENAME TO flow_steps;

CREATE TABLE path_run_steps (
    run_id TEXT NOT NULL REFERENCES flow_runs (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    agent_id TEXT REFERENCES agents (id),
    task TEXT NOT NULL,
    wait INTEGER NOT NULL,
    title TEXT,
    ways TEXT NOT NULL,
    -- Where the bot or the person chose to go from it.
    chosen INTEGER,
    -- What the person added when letting it go on.
    added TEXT,
    -- What the person added for the steps after it: of a step of theirs, or choosing a way.
    said TEXT,
    PRIMARY KEY (run_id, position)
) STRICT, WITHOUT ROWID;

INSERT INTO path_run_steps (run_id, position, agent_id, task, wait, ways, added)
SELECT run_id, position, agent_id, task, wait,
    CASE WHEN EXISTS (SELECT 1 FROM flow_run_steps n
            WHERE n.run_id = s.run_id AND n.position = s.position + 1)
        THEN json_array(json_object('to', position + 1)) ELSE '[]' END,
    added
FROM flow_run_steps s;

DROP TABLE flow_run_steps;
ALTER TABLE path_run_steps RENAME TO flow_run_steps;
