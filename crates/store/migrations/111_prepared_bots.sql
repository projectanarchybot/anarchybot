-- Bots that prepare themselves, and memory: who takes care of a bot, the skills of everybody and
-- who used each, what a person tries a bot with, the bot offered for what keeps being asked, what
-- a group knows, and a change of a shared memory that waits for who wrote it.

-- Who also receives the notices of a bot. NULL: nobody in particular.
ALTER TABLE agents ADD COLUMN carer TEXT;

-- A skill of every bot, the ones to come included.
ALTER TABLE skills ADD COLUMN everyone INTEGER NOT NULL DEFAULT 0;

-- How many times each bot read each skill in a month, `YYYY-MM`, and when last.
CREATE TABLE skill_uses (
    skill_id TEXT NOT NULL REFERENCES skills (id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL,
    month TEXT NOT NULL,
    uses INTEGER NOT NULL,
    used_at INTEGER NOT NULL,
    PRIMARY KEY (skill_id, agent_id, month)
) STRICT, WITHOUT ROWID;

-- What a person asks a bot to try it, what they expect, and what it answered the last two times.
-- Each person has their own: the answers are made with what the bot knows of them.
CREATE TABLE bot_trials (
    agent_id TEXT NOT NULL REFERENCES agents (id) ON DELETE CASCADE,
    person_id TEXT NOT NULL,
    position INTEGER NOT NULL,
    ask TEXT NOT NULL,
    expect TEXT NOT NULL,
    answer TEXT,
    former TEXT,
    PRIMARY KEY (agent_id, person_id, position)
) STRICT, WITHOUT ROWID;

-- What the last round of each cost, in dollars, when the tool said.
CREATE TABLE bot_trial_rounds (
    agent_id TEXT NOT NULL REFERENCES agents (id) ON DELETE CASCADE,
    person_id TEXT NOT NULL,
    cost REAL,
    at INTEGER NOT NULL,
    PRIMARY KEY (agent_id, person_id)
) STRICT, WITHOUT ROWID;

-- A bot offered for a kind of request. It stays after the conversation it was offered in, so that
-- the same kind is never offered twice and a no holds for good.
CREATE TABLE bot_offers (
    id TEXT PRIMARY KEY,
    person_id TEXT NOT NULL,
    conversation_id TEXT NOT NULL,
    words TEXT NOT NULL,
    label TEXT NOT NULL,
    times INTEGER NOT NULL,
    answered INTEGER NOT NULL DEFAULT 0
) STRICT, WITHOUT ROWID;

CREATE INDEX bot_offers_by_person ON bot_offers (person_id);

-- What the people of a group want its bots to know there, and nowhere else.
CREATE TABLE group_facts (
    id TEXT PRIMARY KEY,
    conversation_id TEXT NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    person_id TEXT NOT NULL,
    text TEXT NOT NULL,
    at INTEGER NOT NULL,
    -- A change of another person that waits for who wrote it. Without `changed_to` it would be
    -- taken away.
    changed_by TEXT,
    changed_to TEXT
) STRICT, WITHOUT ROWID;

CREATE INDEX group_facts_of ON group_facts (conversation_id);

-- Who a memory came from, so that a change of another person can wait for them.
ALTER TABLE memory_notes ADD COLUMN by_person TEXT;
-- What everybody already had was written by the owner, the only one there then.
UPDATE memory_notes SET by_person = 'owner' WHERE owner IS NULL;

-- A change of a shared memory that waits for who wrote it. `text` is NULL to take it away.
CREATE TABLE note_changes (
    note_id TEXT PRIMARY KEY REFERENCES memory_notes (id) ON DELETE CASCADE,
    by_person TEXT NOT NULL,
    text TEXT,
    at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
