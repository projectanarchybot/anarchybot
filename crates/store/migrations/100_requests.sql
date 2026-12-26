-- What a request weighs, why it was refused and how the action ended; what stands without asking,
-- since when and how often it was used; how long a request waits; and the codes by which a serious
-- request is answered outside the program.

-- How much care an answer takes: `light` may be answered with others, `alone` one by one, `hold`
-- by holding the button. One made before this is answered one by one.
ALTER TABLE approvals ADD COLUMN weight TEXT NOT NULL DEFAULT 'alone'
    CHECK (weight IN ('light', 'alone', 'hold'));
-- What the person wrote with a no.
ALTER TABLE approvals ADD COLUMN said TEXT;
-- Whether what was allowed worked, once it ended.
ALTER TABLE approvals ADD COLUMN worked INTEGER;
-- A yes for good that was taken back.
ALTER TABLE approvals ADD COLUMN revoked INTEGER NOT NULL DEFAULT 0;
-- Times a yes for good let the same go again. -1: before it was counted.
ALTER TABLE approvals ADD COLUMN uses INTEGER NOT NULL DEFAULT 0;
UPDATE approvals SET uses = -1 WHERE answer = 'always';
-- An e-mail was already sent about its wait.
ALTER TABLE approvals ADD COLUMN mailed INTEGER NOT NULL DEFAULT 0;
-- What expired before this was never told, and is not told now.
UPDATE approvals SET told = 1 WHERE answer = 'expired';

-- Where a request came from is looked up by its turn.
CREATE INDEX routine_runs_by_turn ON routine_runs (turn);

-- How long what a person is asked waits, and whether an e-mail tells them of a long wait. No row:
-- as the server does by itself, and no e-mail.
CREATE TABLE request_waits (
    person_id TEXT PRIMARY KEY NOT NULL REFERENCES people (id) ON DELETE CASCADE,
    -- In milliseconds. Empty: as the server does by itself.
    lasts INTEGER CHECK (lasts > 0),
    mail INTEGER NOT NULL DEFAULT 0
) STRICT, WITHOUT ROWID;

CREATE TRIGGER request_waits_without_person AFTER UPDATE OF removed_at ON people
WHEN new.removed_at IS NOT NULL
BEGIN
    DELETE FROM request_waits WHERE person_id = new.id;
END;

-- The code the program shows to whom answers a serious request in a chat. One per request and
-- person; its tries never come back.
CREATE TABLE chat_codes (
    approval_id TEXT NOT NULL REFERENCES approvals (id) ON DELETE CASCADE,
    person_id TEXT NOT NULL,
    code TEXT,
    expires_at INTEGER NOT NULL,
    tries INTEGER NOT NULL,
    PRIMARY KEY (approval_id, person_id)
) STRICT, WITHOUT ROWID;

CREATE TRIGGER chat_codes_of_an_answered_request AFTER UPDATE OF answer ON approvals
WHEN new.answer IS NOT NULL
BEGIN
    DELETE FROM chat_codes WHERE approval_id = new.id;
END;

-- Since when each standing leave holds and how often it was used. A leave with no row was given
-- before this: neither is known. Keys: `bot:{agent}`, `area:{agent}:{area}`,
-- `app:{agent}:{connector}`, `spend:{agent}:{connector}:{tool}`, `pay:{agent}:{person}`,
-- `site:{password}:{agent}`.
CREATE TABLE standing (
    key TEXT PRIMARY KEY NOT NULL,
    since INTEGER,
    uses INTEGER NOT NULL DEFAULT 0
) STRICT, WITHOUT ROWID;

CREATE TRIGGER standing_of_a_bot_that_begins_alone AFTER INSERT ON agents
WHEN new.autonomy = 'act'
BEGIN
    INSERT OR REPLACE INTO standing (key, since)
    VALUES ('bot:' || new.id, unixepoch() * 1000);
END;

CREATE TRIGGER standing_of_a_bot AFTER UPDATE OF autonomy ON agents
WHEN new.autonomy <> old.autonomy
BEGIN
    DELETE FROM standing WHERE key = 'bot:' || new.id;
    INSERT INTO standing (key, since)
    SELECT 'bot:' || new.id, unixepoch() * 1000 WHERE new.autonomy = 'act';
END;

CREATE TRIGGER standing_of_a_removed_bot AFTER UPDATE OF removed_at ON agents
WHEN new.removed_at IS NOT NULL
BEGIN
    DELETE FROM standing WHERE key = 'bot:' || new.id OR key GLOB 'area:' || new.id || ':*'
        OR key GLOB 'app:' || new.id || ':*' OR key GLOB 'spend:' || new.id || ':*'
        OR key GLOB 'pay:' || new.id || ':*' OR key GLOB 'site:*:' || new.id;
END;

CREATE TRIGGER standing_of_trust AFTER INSERT ON trust
BEGIN
    INSERT OR IGNORE INTO standing (key, since)
    SELECT 'area:' || new.agent_id || ':' || one.key, unixepoch() * 1000
        FROM json_each(new.data, '$.areas') one WHERE one.value = 'does';
    INSERT OR IGNORE INTO standing (key, since)
    SELECT 'spend:' || new.agent_id || ':' || app.key || ':' || tool.key, unixepoch() * 1000
        FROM json_each(new.data, '$.spends') app, json_each(app.value) tool WHERE tool.value = 0;
END;

CREATE TRIGGER standing_of_changed_trust AFTER UPDATE OF data ON trust
BEGIN
    DELETE FROM standing WHERE key GLOB 'area:' || new.agent_id || ':*'
        AND substr(key, length(new.agent_id) + 7) NOT IN (SELECT one.key
            FROM json_each(new.data, '$.areas') one WHERE one.value = 'does');
    DELETE FROM standing WHERE key GLOB 'spend:' || new.agent_id || ':*'
        AND substr(key, length(new.agent_id) + 8) NOT IN (SELECT app.key || ':' || tool.key
            FROM json_each(new.data, '$.spends') app, json_each(app.value) tool
            WHERE tool.value = 0);
    -- Only what was not let before: the date of the others stays.
    INSERT OR IGNORE INTO standing (key, since)
    SELECT 'area:' || new.agent_id || ':' || one.key, unixepoch() * 1000
        FROM json_each(new.data, '$.areas') one WHERE one.value = 'does'
            AND ifnull(json_extract(old.data, '$.areas.' || one.key), '') <> 'does';
    INSERT OR IGNORE INTO standing (key, since)
    SELECT 'spend:' || new.agent_id || ':' || app.key || ':' || tool.key, unixepoch() * 1000
        FROM json_each(new.data, '$.spends') app, json_each(app.value) tool WHERE tool.value = 0
            AND NOT EXISTS (SELECT 1 FROM json_each(old.data, '$.spends') a, json_each(a.value) t
                WHERE a.key = app.key AND t.key = tool.key AND t.value = 0);
END;

CREATE TRIGGER standing_of_an_app AFTER INSERT ON agent_connectors
WHEN new.level = 'does'
BEGIN
    INSERT OR IGNORE INTO standing (key, since)
    VALUES ('app:' || new.agent_id || ':' || new.connector_id, unixepoch() * 1000);
END;

CREATE TRIGGER standing_of_a_changed_app AFTER UPDATE OF level ON agent_connectors
WHEN new.level IS NOT old.level
BEGIN
    DELETE FROM standing WHERE key = 'app:' || new.agent_id || ':' || new.connector_id;
    INSERT INTO standing (key, since)
    SELECT 'app:' || new.agent_id || ':' || new.connector_id, unixepoch() * 1000
        WHERE new.level = 'does';
END;

CREATE TRIGGER standing_of_an_app_taken AFTER DELETE ON agent_connectors
BEGIN
    DELETE FROM standing WHERE key = 'app:' || old.agent_id || ':' || old.connector_id;
END;

CREATE TRIGGER standing_of_paying_alone AFTER INSERT ON pay_alone
BEGIN
    INSERT OR IGNORE INTO standing (key, since)
    VALUES ('pay:' || new.agent_id || ':' || new.person, unixepoch() * 1000);
END;

CREATE TRIGGER standing_of_paying_no_more AFTER DELETE ON pay_alone
BEGIN
    DELETE FROM standing WHERE key = 'pay:' || old.agent_id || ':' || old.person;
END;

CREATE TRIGGER standing_of_a_site AFTER INSERT ON site_password_agents
BEGIN
    INSERT OR IGNORE INTO standing (key, since)
    VALUES ('site:' || new.password_id || ':' || new.agent_id, unixepoch() * 1000);
END;

CREATE TRIGGER standing_of_a_site_taken AFTER DELETE ON site_password_agents
BEGIN
    DELETE FROM standing WHERE key = 'site:' || old.password_id || ':' || old.agent_id;
END;
