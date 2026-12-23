-- Meetings of the bots of a group, in the conversation of the group. Who speaks and when it ends
-- are decided here and in code, never read out of what a bot says.

CREATE TABLE meetings (
    id TEXT PRIMARY KEY,
    conversation_id TEXT NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    -- Conducts and notes, and speaks when nobody else is to.
    chair TEXT NOT NULL REFERENCES agents (id),
    -- Who marked it: whose things its turns reach, and who is told of what needs them.
    person_id TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('planned', 'going', 'ended')),
    by_voice INTEGER NOT NULL DEFAULT 0,
    -- Nobody is there to answer: it never waits for the person.
    alone INTEGER NOT NULL DEFAULT 0,
    -- Whether what is confirmed as a task goes to the board.
    to_board INTEGER NOT NULL DEFAULT 1,
    -- 'once', 'week' or 'day'; the day of a week (1 is Monday) and `HH:MM`, '' for no hour.
    every TEXT NOT NULL DEFAULT 'once' CHECK (every IN ('once', 'week', 'day')),
    weekday INTEGER NOT NULL DEFAULT 1,
    at_hour TEXT NOT NULL DEFAULT '',
    zone TEXT NOT NULL DEFAULT 'UTC',
    routine_id TEXT REFERENCES routines (id) ON DELETE SET NULL,
    -- The hour the next one was prepared for.
    prepared_for INTEGER,
    -- NULL: counted from the agenda.
    turn_limit INTEGER,
    turns INTEGER NOT NULL DEFAULT 0,
    -- A bot asked the person something.
    asking INTEGER NOT NULL DEFAULT 0,
    -- The person said something that no bot answered yet.
    heard INTEGER NOT NULL DEFAULT 0,
    -- What was said so far of it was not yet heard out, by voice.
    held INTEGER NOT NULL DEFAULT 0,
    -- The blocks on the screen, as JSON.
    shown TEXT,
    -- Where what was said begins and ends.
    first_message INTEGER,
    last_message INTEGER,
    started_at INTEGER,
    ended_at INTEGER
) STRICT;

CREATE INDEX meetings_by_conversation ON meetings (conversation_id, state);
CREATE UNIQUE INDEX meetings_planned ON meetings (conversation_id) WHERE state = 'planned';
CREATE UNIQUE INDEX meetings_going ON meetings (conversation_id) WHERE state = 'going';
CREATE INDEX meetings_by_routine ON meetings (routine_id) WHERE routine_id IS NOT NULL;

CREATE TABLE meeting_bots (
    meeting_id TEXT NOT NULL REFERENCES meetings (id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL REFERENCES agents (id),
    position INTEGER NOT NULL,
    -- What it prepared before the hour.
    notes TEXT,
    -- It did not answer when it was its turn, or was not ready at the hour.
    missed INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (meeting_id, agent_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE meeting_topics (
    id INTEGER PRIMARY KEY,
    meeting_id TEXT NOT NULL REFERENCES meetings (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    title TEXT NOT NULL,
    agent_id TEXT REFERENCES agents (id),
    minutes INTEGER NOT NULL,
    -- Its first turn was given.
    opened INTEGER NOT NULL DEFAULT 0,
    done INTEGER NOT NULL DEFAULT 0,
    -- What was agreed the time before is looked at.
    recap INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE INDEX meeting_topics_by_meeting ON meeting_topics (meeting_id, position);

-- Who asked to speak. One named by the person goes before who raised a hand.
CREATE TABLE meeting_hands (
    seq INTEGER PRIMARY KEY,
    meeting_id TEXT NOT NULL REFERENCES meetings (id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL REFERENCES agents (id),
    -- NULL: the topic it is on.
    topic INTEGER REFERENCES meeting_topics (id) ON DELETE CASCADE,
    named INTEGER NOT NULL
) STRICT;

CREATE INDEX meeting_hands_by_meeting ON meeting_hands (meeting_id, seq);

CREATE TABLE meeting_points (
    seq INTEGER PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    meeting_id TEXT NOT NULL REFERENCES meetings (id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('decided', 'task', 'open')),
    text TEXT NOT NULL,
    agent_id TEXT REFERENCES agents (id),
    -- `YYYY-MM-DD`.
    due TEXT,
    topic TEXT NOT NULL,
    -- The answers offered for an open one, as a JSON array.
    options TEXT,
    -- The switch of a task before it is confirmed.
    kept INTEGER NOT NULL DEFAULT 1,
    -- A task confirmed: the item of the board that has this id.
    confirmed INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE INDEX meeting_points_by_meeting ON meeting_points (meeting_id, seq);

ALTER TABLE turns ADD COLUMN meeting TEXT REFERENCES meetings (id) ON DELETE SET NULL;
ALTER TABLE turns ADD COLUMN meeting_part TEXT
    CHECK (meeting_part IN ('prepare', 'speak', 'close'));
CREATE INDEX turns_by_meeting ON turns (meeting, id) WHERE meeting IS NOT NULL;
-- One speaks at a time.
CREATE UNIQUE INDEX meeting_speaker ON turns (meeting)
    WHERE meeting IS NOT NULL AND meeting_part <> 'prepare' AND state IN ('queued', 'running');
-- A turn of a meeting never joins what was asked of the bot.
DROP INDEX turns_queued;
CREATE UNIQUE INDEX turns_queued ON turns (conversation_id, agent_id)
    WHERE state = 'queued' AND asked = 0 AND run IS NULL AND meeting IS NULL;
