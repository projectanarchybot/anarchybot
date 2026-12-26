-- Ties with what is outside: a bot at a site, groups of Telegram, another system told of what
-- ends, a folder of notes and the AI of this computer.

-- A bot that answers at the site of a person. Off until turned on.
CREATE TABLE site_desks (
    agent TEXT PRIMARY KEY REFERENCES agents (id) ON DELETE CASCADE,
    person TEXT NOT NULL,
    live INTEGER NOT NULL,
    site TEXT NOT NULL,
    -- The one document it may read to a visitor. NULL: nothing but the talk itself.
    document TEXT,
    daily_usd REAL NOT NULL,
    -- What names its window. It is in the code of the site, so it opens nothing by itself.
    token TEXT NOT NULL UNIQUE
) STRICT;

CREATE TABLE site_days (
    agent TEXT NOT NULL REFERENCES site_desks (agent) ON DELETE CASCADE,
    day INTEGER NOT NULL,
    usd REAL NOT NULL,
    asked INTEGER NOT NULL,
    PRIMARY KEY (agent, day)
) STRICT, WITHOUT ROWID;

-- Each visitor is a talk apart, which no bot of the person ever reads.
CREATE TABLE site_visits (
    -- Known by the window of that visitor alone.
    id TEXT PRIMARY KEY,
    agent TEXT NOT NULL REFERENCES site_desks (agent) ON DELETE CASCADE,
    started_at INTEGER NOT NULL,
    said_at INTEGER NOT NULL,
    wants_person INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE INDEX site_visits_by_desk ON site_visits (agent, said_at);

CREATE TABLE site_says (
    seq INTEGER PRIMARY KEY,
    visit TEXT NOT NULL REFERENCES site_visits (id) ON DELETE CASCADE,
    -- 'visitor', 'bot' or 'person'.
    who TEXT NOT NULL,
    text TEXT NOT NULL,
    at INTEGER NOT NULL
) STRICT;

CREATE INDEX site_says_by_visit ON site_says (visit, seq);

-- A group of Telegram the bot was called in. It answers there only once allowed.
CREATE TABLE telegram_groups (
    chat TEXT PRIMARY KEY,
    person TEXT NOT NULL,
    title TEXT NOT NULL,
    allowed INTEGER NOT NULL DEFAULT 0,
    seen_at INTEGER NOT NULL
) STRICT;

-- The other system a person has told of what ends. Its link and the key that signs are sealed:
-- a link often carries a key of its own.
CREATE TABLE tells (
    person TEXT PRIMARY KEY,
    host TEXT NOT NULL,
    link_nonce BLOB NOT NULL,
    link BLOB NOT NULL,
    key_nonce BLOB NOT NULL,
    key BLOB NOT NULL,
    routines INTEGER NOT NULL,
    flows INTEGER NOT NULL,
    requests INTEGER NOT NULL
) STRICT;

CREATE TABLE tell_calls (
    -- Sent with each try, for the other side to take it once.
    id TEXT PRIMARY KEY,
    person TEXT NOT NULL REFERENCES tells (person) ON DELETE CASCADE,
    -- What happened, so that one thing is queued once.
    about TEXT NOT NULL,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    result TEXT NOT NULL,
    at INTEGER NOT NULL,
    state TEXT NOT NULL DEFAULT 'waiting',
    tries INTEGER NOT NULL DEFAULT 0,
    next_at INTEGER NOT NULL,
    UNIQUE (person, about)
) STRICT;

CREATE INDEX tell_calls_due ON tell_calls (next_at) WHERE state = 'waiting';

CREATE TRIGGER tell_of_routine AFTER UPDATE OF state ON turns
WHEN OLD.state = 'running' AND NEW.state IN ('done', 'failed') AND NEW.run IS NULL
BEGIN
    INSERT OR IGNORE INTO tell_calls (id, person, about, kind, name, result, at, next_at)
    SELECT lower(hex(randomblob(16))), t.person, 'turn:' || NEW.id, 'routine', o.name, NEW.state,
        ifnull(NEW.ended_at, 0), ifnull(NEW.ended_at, 0)
    FROM routine_runs r
    JOIN routines o ON o.id = r.routine_id
    JOIN tells t ON t.person = o.person_id
    WHERE r.turn = NEW.id AND t.routines;
END;

CREATE TRIGGER tell_of_flow AFTER UPDATE OF state ON flow_runs
WHEN OLD.state = 'running' AND NEW.state IN ('done', 'failed')
BEGIN
    INSERT OR IGNORE INTO tell_calls (id, person, about, kind, name, result, at, next_at)
    SELECT lower(hex(randomblob(16))), t.person, 'run:' || NEW.id, 'flow', NEW.name, NEW.state,
        ifnull(NEW.ended_at, 0), ifnull(NEW.ended_at, 0)
    FROM tells t
    WHERE t.flows
        AND t.person = (SELECT asker FROM turns WHERE run = NEW.id ORDER BY id LIMIT 1);
END;

-- Of a request only its answer is told: what it asked may carry anything.
CREATE TRIGGER tell_of_request AFTER UPDATE OF answer ON approvals
WHEN OLD.answer IS NULL AND NEW.answer IS NOT NULL AND NEW.answer <> 'expired'
BEGIN
    INSERT OR IGNORE INTO tell_calls (id, person, about, kind, name, result, at, next_at)
    SELECT lower(hex(randomblob(16))), t.person, 'ask:' || NEW.id, 'request', a.name,
        iif(NEW.answer = 'refuse', 'refused', 'allowed'),
        ifnull(NEW.answered_at, 0), ifnull(NEW.answered_at, 0)
    FROM turns u
    JOIN tells t ON t.person = u.asker
    JOIN agents a ON a.id = NEW.agent_id
    WHERE u.id = NEW.turn AND t.requests;
END;

-- The folder of notes of the owner, read where it is.
CREATE TABLE note_folders (
    person TEXT PRIMARY KEY,
    path TEXT NOT NULL
) STRICT;

CREATE TABLE note_files (
    id INTEGER PRIMARY KEY,
    person TEXT NOT NULL REFERENCES note_folders (person) ON DELETE CASCADE,
    path TEXT NOT NULL,
    changed INTEGER NOT NULL,
    UNIQUE (person, path)
) STRICT;

-- Only the words: the text stays in the file.
CREATE VIRTUAL TABLE note_words USING fts5(
    text,
    content = '',
    contentless_delete = 1,
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TABLE note_links (
    file INTEGER NOT NULL REFERENCES note_files (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    PRIMARY KEY (file, name)
) STRICT, WITHOUT ROWID;

CREATE INDEX note_links_by_name ON note_links (name);

-- The programs of AI of this computer the person was offered and did not take.
CREATE TABLE local_ai_dismissed (
    address TEXT PRIMARY KEY
) STRICT;
