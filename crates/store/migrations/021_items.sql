-- The things of the assistant: tasks, bills, contacts and the rest, one table for all of them,
-- told apart by `kind`. Also whom each answer acts for, so that the things of one person are never
-- reached by what another asked.

CREATE TABLE items (
    seq INTEGER PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    kind TEXT NOT NULL,
    -- The person it belongs to. NULL: everybody's.
    owner TEXT,
    -- The list or subject it is in, '' for none.
    list TEXT NOT NULL,
    title TEXT NOT NULL,
    text TEXT NOT NULL,
    -- JSON with the fields of its kind. Sensitive ones are sealed inside it.
    data TEXT NOT NULL,
    -- The date in its zone, and the instant only when it has an hour.
    day TEXT,
    due_at INTEGER,
    zone TEXT NOT NULL,
    -- JSON of how it repeats.
    repeat TEXT,
    remind_at INTEGER,
    insist INTEGER NOT NULL,
    done_at INTEGER,
    version INTEGER NOT NULL,
    -- A person, or the name of the agent.
    made_by TEXT NOT NULL,
    conversation_id TEXT REFERENCES conversations (id),
    created_at INTEGER NOT NULL,
    changed_at INTEGER NOT NULL,
    -- What the clock keeps: how many times this occurrence was told and since when, and the time
    -- of a notice that was decided and not yet sent.
    told INTEGER NOT NULL DEFAULT 0,
    first_told INTEGER,
    telling INTEGER,
    -- Of a task, on the board: its stage, who does it, its place inside the stage (a key that
    -- sorts, so that moving one never rewrites the others) and the steps done. `working` while the
    -- stage follows the turn of its conversation, and `reason` why that last came back undone.
    stage TEXT CHECK (stage IN ('todo', 'doing', 'waiting', 'done')),
    agent_id TEXT REFERENCES agents (id),
    position TEXT,
    steps_done INTEGER,
    steps_total INTEGER,
    working INTEGER NOT NULL DEFAULT 0,
    reason TEXT,
    CHECK (due_at IS NULL OR day IS NOT NULL)
) STRICT;

CREATE INDEX items_by_day ON items (day, due_at);
CREATE INDEX items_by_reminder ON items (remind_at) WHERE remind_at IS NOT NULL;
CREATE INDEX items_to_tell ON items (telling) WHERE telling IS NOT NULL;
CREATE INDEX items_by_conversation ON items (conversation_id) WHERE conversation_id IS NOT NULL;

CREATE INDEX items_by_stage ON items (stage, position) WHERE stage IS NOT NULL;
CREATE INDEX items_working ON items (working) WHERE working;

-- Grows whenever a card changes stage, so that the pages know to look again, whatever moved it.
CREATE TABLE board (rev INTEGER NOT NULL) STRICT;
INSERT INTO board (rev) VALUES (0);

CREATE TRIGGER items_moved AFTER UPDATE OF stage ON items WHEN old.stage IS NOT new.stage BEGIN
    UPDATE board SET rev = rev + 1;
END;

-- Words of the titles and texts, without case or accents, as those of the messages.
CREATE VIRTUAL TABLE item_words USING fts5(
    title,
    text,
    content = 'items',
    content_rowid = 'seq',
    tokenize = 'unicode61 remove_diacritics 2',
    prefix = '1 2 3'
);

CREATE TRIGGER items_indexed AFTER INSERT ON items BEGIN
    INSERT INTO item_words (rowid, title, text) VALUES (new.seq, new.title, new.text);
END;

CREATE TRIGGER items_reindexed AFTER UPDATE OF title, text ON items BEGIN
    INSERT INTO item_words (item_words, rowid, title, text)
        VALUES ('delete', old.seq, old.title, old.text);
    INSERT INTO item_words (rowid, title, text) VALUES (new.seq, new.title, new.text);
END;

CREATE TRIGGER items_unindexed AFTER DELETE ON items BEGIN
    INSERT INTO item_words (item_words, rowid, title, text)
        VALUES ('delete', old.seq, old.title, old.text);
END;

-- Each change of an item, with what it was before: the history, and what undo reads.
CREATE TABLE item_changes (
    seq INTEGER PRIMARY KEY,
    item TEXT NOT NULL,
    -- The version the change made.
    version INTEGER NOT NULL,
    -- Who the item belonged to, so that history never shows another person's.
    owner TEXT,
    -- JSON of the item before. NULL: the change created it.
    before TEXT,
    at INTEGER NOT NULL,
    author TEXT NOT NULL,
    conversation TEXT
) STRICT;

CREATE INDEX item_changes_by_item ON item_changes (item, seq);
CREATE INDEX item_changes_by_conversation ON item_changes (conversation)
    WHERE conversation IS NOT NULL;
CREATE INDEX item_changes_by_time ON item_changes (at);

-- When each person is, and when not to disturb them (JSON).
ALTER TABLE people ADD COLUMN zone TEXT;
ALTER TABLE people ADD COLUMN quiet TEXT;

-- Reminders are a kind of notice of their own.
ALTER TABLE notice_ways ADD COLUMN reminders INTEGER NOT NULL DEFAULT 1;

-- Whom an answer acts for: a person, or '' when it must reach nobody's own things. A session holds
-- what its answers read, so it is only continued for the same one.
ALTER TABLE turns ADD COLUMN asker TEXT NOT NULL DEFAULT 'owner';
ALTER TABLE sessions ADD COLUMN asker TEXT NOT NULL DEFAULT 'owner';

-- Who wrote what a routine asks, and whom each of its runs acts for.
ALTER TABLE routines ADD COLUMN person_id TEXT NOT NULL DEFAULT 'owner';
ALTER TABLE routine_runs ADD COLUMN asker TEXT NOT NULL DEFAULT 'owner';
