-- Where an answer came from: what tools of ours gave the bot while it was written, kept under the
-- message. What is shown of it is decided at each reading, by who is looking.

CREATE TABLE answer_sources (
    message INTEGER NOT NULL REFERENCES messages (seq) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    -- What it points to, as its own table or tool names it.
    ref TEXT NOT NULL,
    title TEXT NOT NULL,
    -- The date the piece is of, `YYYY-MM-DD`, when it has one.
    day TEXT,
    -- Of a thing: its kind and its list, which say where it lives.
    item_kind TEXT NOT NULL,
    list TEXT NOT NULL,
    -- Who may see it once what it points to is gone, and always for what is of one person only,
    -- as mail and events. NULL: everybody.
    owner TEXT,
    UNIQUE (message, kind, ref)
) STRICT;

CREATE INDEX answer_sources_by_ref ON answer_sources (kind, ref);

-- Forgetting a memory or erasing a document takes its title out too. A thing of any other kind
-- that is removed stays, and is told as gone.
CREATE TRIGGER notes_sources_forgotten AFTER DELETE ON memory_notes BEGIN
    DELETE FROM answer_sources WHERE kind = 'note' AND ref = old.id;
END;

CREATE TRIGGER pages_sources_forgotten AFTER DELETE ON memory_pages BEGIN
    DELETE FROM answer_sources WHERE kind = 'page' AND ref = old.id;
END;

CREATE TRIGGER documents_sources_forgotten AFTER DELETE ON items
WHEN old.kind = 'document' BEGIN
    DELETE FROM answer_sources WHERE kind = 'document' AND ref = old.id;
END;
