-- Mending, taking away and explaining again what was said, and old conversations that leave.

-- A version of a conversation that is not on the screen is held by a conversation of its own,
-- already removed, so that no list, search nor bot reads it.
ALTER TABLE conversations ADD COLUMN shadow_of TEXT REFERENCES conversations (id);
CREATE INDEX conversations_shadows ON conversations (shadow_of) WHERE shadow_of IS NOT NULL;

-- The first message of each version of something mended. `root` is the one of the first version,
-- which names the set; the one on the screen is the one whose message is in the conversation.
CREATE TABLE versions (
    message INTEGER PRIMARY KEY REFERENCES messages (seq) ON DELETE CASCADE,
    root INTEGER NOT NULL
) STRICT;
CREATE INDEX versions_of ON versions (root, message);

-- Every record of a conversation the engines keep on disk, to be deleted when what it holds
-- goes. One that is `gone` waits to be deleted, so that a restart in the middle loses nothing.
CREATE TABLE transcripts (
    engine TEXT NOT NULL,
    session TEXT NOT NULL,
    account TEXT NOT NULL,
    conversation_id TEXT NOT NULL,
    agent_id TEXT NOT NULL,
    gone INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (engine, session)
) STRICT, WITHOUT ROWID;
CREATE INDEX transcripts_of ON transcripts (conversation_id, agent_id);
CREATE INDEX transcripts_gone ON transcripts (engine) WHERE gone;
-- The name of a thread of Codex ends at the sign of which tools it was given.
INSERT OR IGNORE INTO transcripts (engine, session, account, conversation_id, agent_id)
    SELECT engine, substr(session, 1, instr(session || '#', '#') - 1), account, conversation_id,
        agent_id
    FROM sessions WHERE session <> '';

-- A file of something taken away that something else still uses: kept, and no longer of the
-- conversation.
ALTER TABLE attachments ADD COLUMN taken INTEGER NOT NULL DEFAULT 0;

-- A memory that came from something taken away says so.
ALTER TABLE memory_notes ADD COLUMN source_taken INTEGER NOT NULL DEFAULT 0;
ALTER TABLE memory_pages ADD COLUMN source_taken INTEGER NOT NULL DEFAULT 0;

-- What a bot said in other words about a request that still waits.
CREATE TABLE explanations (
    approval_id TEXT NOT NULL REFERENCES approvals (id) ON DELETE CASCADE,
    place INTEGER NOT NULL,
    at INTEGER NOT NULL,
    text TEXT NOT NULL,
    PRIMARY KEY (approval_id, place)
) STRICT, WITHOUT ROWID;

-- After how many months with nobody writing the conversations of a person leave. A person with
-- no row keeps them all.
CREATE TABLE old_conversations (
    person TEXT PRIMARY KEY,
    months INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
-- When a person asked for one to stay, and when one that was told about leaves.
ALTER TABLE conversations ADD COLUMN kept_at INTEGER;
ALTER TABLE conversations ADD COLUMN leaves_at INTEGER;
CREATE INDEX conversations_leaving ON conversations (leaves_at) WHERE leaves_at IS NOT NULL;

-- What is deleted leaves nothing behind in the indexes of words either.
INSERT INTO message_words (message_words, rank) VALUES ('secure-delete', 1);
INSERT INTO shelf_words (shelf_words, rank) VALUES ('secure-delete', 1);
