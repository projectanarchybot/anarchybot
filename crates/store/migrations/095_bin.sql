-- What was removed stays 30 days. Its rows are moved out of their tables into these, so that no
-- list, search, memory or summary has to leave it out, and are put back as they were when asked.
CREATE TABLE bin (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL,
    -- The id of what was removed.
    subject TEXT NOT NULL,
    name TEXT NOT NULL,
    -- The kind of a thing, such as a task or an event.
    sort TEXT,
    -- Who removed it, and whose it was. A thing of everybody has no owner.
    person TEXT NOT NULL,
    owner TEXT,
    -- It had a key or a link of its own, which is gone for good.
    keyed INTEGER NOT NULL DEFAULT 0,
    at INTEGER NOT NULL
) STRICT;

CREATE INDEX bin_by_time ON bin (at);
CREATE INDEX bin_by_subject ON bin (subject);

-- What a removal deleted or changed, in the order it did. No key, password or secret is in them.
CREATE TABLE bin_rows (
    entry TEXT NOT NULL REFERENCES bin (id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    tbl TEXT NOT NULL,
    -- 'deleted' or 'changed'.
    op TEXT NOT NULL,
    -- The columns that find the row, the row as it was and, when changed, as it became.
    key TEXT NOT NULL,
    old TEXT NOT NULL,
    new TEXT,
    PRIMARY KEY (entry, seq)
) STRICT, WITHOUT ROWID;

-- The files that left with it, kept aside under `.bin` in the folder of the files.
CREATE TABLE bin_files (
    entry TEXT NOT NULL REFERENCES bin (id) ON DELETE CASCADE,
    conversation_id TEXT NOT NULL,
    file_id TEXT NOT NULL,
    extension TEXT NOT NULL,
    PRIMARY KEY (entry, file_id)
) STRICT, WITHOUT ROWID;
