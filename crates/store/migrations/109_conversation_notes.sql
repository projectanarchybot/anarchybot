-- What a conversation keeps beside its messages: votes, the last picture of the page a bot used,
-- the summary as the person corrected it and the notes of its subject.

-- Put under a message, and gone with it.
CREATE TABLE votes (
    id TEXT PRIMARY KEY,
    conversation_id TEXT NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    message INTEGER NOT NULL REFERENCES messages (seq) ON DELETE CASCADE,
    question TEXT NOT NULL,
    -- A JSON list of texts.
    options TEXT NOT NULL,
    several INTEGER NOT NULL,
    -- Nobody, nor any bot, is told who voted for what.
    secret INTEGER NOT NULL,
    ends_at INTEGER NOT NULL
) STRICT;

CREATE INDEX votes_of_message ON votes (message);
CREATE INDEX votes_of_conversation ON votes (conversation_id);

CREATE TABLE ballots (
    vote TEXT NOT NULL REFERENCES votes (id) ON DELETE CASCADE,
    person TEXT NOT NULL,
    choice INTEGER NOT NULL,
    PRIMARY KEY (vote, person, choice)
) STRICT, WITHOUT ROWID;

-- A small picture of how the page ended, for the person whose browser it was alone. Kept as
-- text, which what is removed and can come back is kept as.
CREATE TABLE page_pictures (
    message INTEGER PRIMARY KEY REFERENCES messages (seq) ON DELETE CASCADE,
    person TEXT NOT NULL,
    jpeg TEXT NOT NULL
) STRICT;

-- The summary as a person wrote it. It stands over what bots summarize afterwards, which never
-- writes here.
CREATE TABLE corrected_summaries (
    conversation_id TEXT NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    person TEXT NOT NULL,
    text TEXT NOT NULL,
    -- The last message it covers.
    upto INTEGER NOT NULL,
    PRIMARY KEY (conversation_id, person)
) STRICT, WITHOUT ROWID;

-- The notes of the subject of a conversation, which its bots read by a tool.
CREATE TABLE subject_notes (
    conversation_id TEXT PRIMARY KEY REFERENCES conversations (id) ON DELETE CASCADE,
    text TEXT NOT NULL
) STRICT, WITHOUT ROWID;
