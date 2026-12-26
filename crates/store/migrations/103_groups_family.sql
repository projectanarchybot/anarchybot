-- Groups and family: what the bots of a group are told and who writes there, its picture, a bot
-- stopped in one group, what only one person of a group reads, how far each one saw, what a
-- conversation had while somebody was away from it, and who answers for who is away.

-- How one group is, when it is not as groups come. `writers` is a list of person ids, and NULL
-- lets everybody write.
CREATE TABLE group_pages (
    conversation_id TEXT PRIMARY KEY REFERENCES conversations (id) ON DELETE CASCADE,
    told TEXT NOT NULL DEFAULT '',
    writers TEXT,
    photo BLOB,
    taken INTEGER
) STRICT, WITHOUT ROWID;

ALTER TABLE participants ADD COLUMN stopped INTEGER NOT NULL DEFAULT 0;

-- What a bot told one person of a group and nobody else. It is no message: the search, the copies,
-- the summaries and the other bots never meet it. Shown to all or taken away, the words go and the
-- row stays, so that what the bot heard of it is not carried to another conversation.
CREATE TABLE apart_answers (
    id TEXT PRIMARY KEY,
    conversation_id TEXT NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    person_id TEXT NOT NULL,
    agent_id TEXT NOT NULL,
    turn INTEGER NOT NULL,
    after_seq INTEGER NOT NULL,
    at INTEGER NOT NULL,
    text TEXT NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX apart_answers_of ON apart_answers (conversation_id, person_id);
CREATE INDEX apart_answers_by_turn ON apart_answers (turn);

-- How far each person saw each conversation, written when they come to it or leave it, never as
-- they scroll. The `missed` columns keep the last long absence, so that it can be told.
CREATE TABLE read_marks (
    conversation_id TEXT NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    person_id TEXT NOT NULL,
    seq INTEGER NOT NULL,
    at INTEGER NOT NULL,
    missed_after INTEGER,
    missed_upto INTEGER,
    missed_since INTEGER,
    returned_at INTEGER,
    PRIMARY KEY (conversation_id, person_id)
) STRICT, WITHOUT ROWID;

-- Who does not tell what they read, and so is told nothing of what others read.
ALTER TABLE people ADD COLUMN hides_reading INTEGER NOT NULL DEFAULT 0;

-- What was summed up of a stretch of a conversation, for every one who missed the same stretch.
CREATE TABLE missed_summaries (
    conversation_id TEXT NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    after_seq INTEGER NOT NULL,
    upto_seq INTEGER NOT NULL,
    lines TEXT NOT NULL,
    PRIMARY KEY (conversation_id, after_seq, upto_seq)
) STRICT, WITHOUT ROWID;

-- A summary never outlives the words it was made of.
CREATE TRIGGER missed_summaries_of_deleted AFTER DELETE ON messages BEGIN
    DELETE FROM missed_summaries WHERE conversation_id = old.conversation_id
        AND after_seq < old.seq AND upto_seq >= old.seq;
END;

CREATE TRIGGER missed_summaries_of_reworded AFTER UPDATE OF text ON messages
WHEN old.text <> new.text BEGIN
    DELETE FROM missed_summaries WHERE conversation_id = old.conversation_id
        AND after_seq < old.seq AND upto_seq >= old.seq;
END;

-- Who is away, and who answers what their bots ask meanwhile: only once they accept, and never
-- past `until`.
CREATE TABLE stand_ins (
    person_id TEXT PRIMARY KEY,
    delegate_id TEXT,
    accepted INTEGER NOT NULL DEFAULT 0,
    since INTEGER NOT NULL,
    until INTEGER NOT NULL,
    routines INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

-- Which requests somebody else may answer, and for whom one was answered.
ALTER TABLE approvals ADD COLUMN delegable INTEGER NOT NULL DEFAULT 0;
ALTER TABLE approvals ADD COLUMN stood_for TEXT;
