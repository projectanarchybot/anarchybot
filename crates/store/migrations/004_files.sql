-- Files the person gave to a conversation; the bytes are on disk, in the data folder. There is no
-- reference to the conversation on purpose: a file sent along with a new one may arrive first.
CREATE TABLE attachments (
    id TEXT PRIMARY KEY,
    conversation_id TEXT NOT NULL,
    name TEXT NOT NULL,
    extension TEXT NOT NULL,
    kind TEXT NOT NULL,
    bytes INTEGER NOT NULL,
    at INTEGER NOT NULL
) STRICT;

CREATE INDEX attachments_by_conversation ON attachments (conversation_id, at);

-- What the turns of a conversation changed in a repository.
CREATE TABLE changes (
    conversation_id TEXT PRIMARY KEY,
    root TEXT NOT NULL,
    -- The last agent that changed something.
    agent_id TEXT NOT NULL
) STRICT, WITHOUT ROWID;

-- Each changed file as it was before the conversation first changed it.
CREATE TABLE changed_files (
    conversation_id TEXT NOT NULL REFERENCES changes (conversation_id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    -- Both NULL when the file did not exist.
    mode INTEGER,
    blob TEXT,
    PRIMARY KEY (conversation_id, path)
) STRICT, WITHOUT ROWID;
