-- The teams a person put together: the conversation of the group, and what is kept of it.
CREATE TABLE teams (
    conversation_id TEXT PRIMARY KEY NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    -- Which of the ready ones it was made from, when it was.
    ready TEXT,
    icon TEXT NOT NULL,
    color TEXT NOT NULL,
    -- The page of its panel.
    page_id TEXT NOT NULL,
    -- How the system the person already uses is reached.
    linked TEXT CHECK (linked IN ('app', 'key', 'file'))
) STRICT, WITHOUT ROWID;

-- A guest sees only the conversation they were invited to.
ALTER TABLE invitations ADD COLUMN conversation_id TEXT;
ALTER TABLE people ADD COLUMN guest_of TEXT;

-- A task of a meeting given to a person, and not to a bot.
ALTER TABLE meeting_points ADD COLUMN person_id TEXT;
