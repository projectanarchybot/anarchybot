-- What the team keeps between conversations: pages of each project, notes of each agent, and what
-- an agent wants to keep while the person has not said yes. A conversation that was deleted keeps
-- its row, so a reference to one is plain and is cleared where it is deleted.

CREATE TABLE memory_pages (
    seq INTEGER PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    project_id TEXT NOT NULL REFERENCES projects (id),
    -- Empty for a page in no folder.
    folder TEXT NOT NULL,
    title TEXT NOT NULL,
    -- The title without case, so that a name is used once and a link finds it.
    title_key TEXT NOT NULL,
    text TEXT NOT NULL,
    version INTEGER NOT NULL,
    -- Who changed it last. Absent: the person.
    agent_id TEXT REFERENCES agents (id),
    conversation_id TEXT REFERENCES conversations (id),
    changed_at INTEGER NOT NULL,
    UNIQUE (project_id, title_key)
) STRICT;

CREATE INDEX memory_pages_by_change ON memory_pages (project_id, changed_at);

-- A page as it was before a change.
CREATE TABLE memory_versions (
    page_id TEXT NOT NULL REFERENCES memory_pages (id) ON DELETE CASCADE,
    version INTEGER NOT NULL,
    folder TEXT NOT NULL,
    title TEXT NOT NULL,
    text TEXT NOT NULL,
    agent_id TEXT REFERENCES agents (id),
    changed_at INTEGER NOT NULL,
    PRIMARY KEY (page_id, version)
) STRICT;

-- The titles a page mentions as [[Title]], without case.
CREATE TABLE memory_links (
    page_id TEXT NOT NULL REFERENCES memory_pages (id) ON DELETE CASCADE,
    target_key TEXT NOT NULL,
    PRIMARY KEY (page_id, target_key)
) STRICT, WITHOUT ROWID;

CREATE INDEX memory_links_by_target ON memory_links (target_key);

CREATE TABLE memory_notes (
    seq INTEGER PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    agent_id TEXT NOT NULL REFERENCES agents (id),
    conversation_id TEXT REFERENCES conversations (id),
    text TEXT NOT NULL,
    at INTEGER NOT NULL
) STRICT;

CREATE INDEX memory_notes_by_agent ON memory_notes (agent_id, at);

CREATE TABLE memory_proposals (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects (id),
    agent_id TEXT NOT NULL REFERENCES agents (id),
    conversation_id TEXT REFERENCES conversations (id),
    at INTEGER NOT NULL,
    -- The page it changes. Absent for a new page and for a note.
    page_id TEXT REFERENCES memory_pages (id) ON DELETE CASCADE,
    -- The version of the page it was written from, 0 for a new one.
    base_version INTEGER NOT NULL,
    folder TEXT NOT NULL,
    -- Absent for a note.
    title TEXT,
    title_key TEXT,
    text TEXT NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX memory_proposals_by_project ON memory_proposals (project_id, at);

-- Words of the pages and of the notes, without case or accents, as those of the messages.
CREATE VIRTUAL TABLE memory_page_words USING fts5(
    title,
    text,
    content = 'memory_pages',
    content_rowid = 'seq',
    tokenize = 'unicode61 remove_diacritics 2',
    prefix = '1 2 3'
);

CREATE TRIGGER memory_pages_indexed AFTER INSERT ON memory_pages BEGIN
    INSERT INTO memory_page_words (rowid, title, text) VALUES (new.seq, new.title, new.text);
END;

CREATE TRIGGER memory_pages_reindexed AFTER UPDATE OF title, text ON memory_pages BEGIN
    INSERT INTO memory_page_words (memory_page_words, rowid, title, text)
        VALUES ('delete', old.seq, old.title, old.text);
    INSERT INTO memory_page_words (rowid, title, text) VALUES (new.seq, new.title, new.text);
END;

CREATE TRIGGER memory_pages_unindexed AFTER DELETE ON memory_pages BEGIN
    INSERT INTO memory_page_words (memory_page_words, rowid, title, text)
        VALUES ('delete', old.seq, old.title, old.text);
END;

CREATE VIRTUAL TABLE memory_note_words USING fts5(
    text,
    content = 'memory_notes',
    content_rowid = 'seq',
    tokenize = 'unicode61 remove_diacritics 2',
    prefix = '1 2 3'
);

CREATE TRIGGER memory_notes_indexed AFTER INSERT ON memory_notes BEGIN
    INSERT INTO memory_note_words (rowid, text) VALUES (new.seq, new.text);
END;

CREATE TRIGGER memory_notes_unindexed AFTER DELETE ON memory_notes BEGIN
    INSERT INTO memory_note_words (memory_note_words, rowid, text) VALUES ('delete', old.seq, old.text);
END;
