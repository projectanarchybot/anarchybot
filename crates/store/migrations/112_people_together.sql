-- People working together: who is on a task, what was delivered, what each person may spend and
-- who waits at the door.

-- Who is on a task, a person or a bot, and whether their part is done. A task with nobody here is
-- a task as it always was.
CREATE TABLE item_people (
    item TEXT NOT NULL REFERENCES items (id) ON DELETE CASCADE,
    who TEXT NOT NULL,
    bot INTEGER NOT NULL,
    -- The one who answers for the task.
    leads INTEGER NOT NULL DEFAULT 0,
    done_at INTEGER,
    -- Times what was delivered came back.
    returned INTEGER NOT NULL DEFAULT 0,
    at INTEGER NOT NULL,
    PRIMARY KEY (item, who)
) STRICT;
CREATE INDEX item_people_of ON item_people (who);

CREATE TRIGGER item_people_of_a_bot_gone AFTER DELETE ON agents BEGIN
    DELETE FROM item_people WHERE who = old.id AND bot;
    DELETE FROM item_people
        WHERE item IN (SELECT item FROM item_people GROUP BY item HAVING count(*) < 2);
    UPDATE item_people SET leads = 1 WHERE rowid IN (
        SELECT (SELECT p.rowid FROM item_people p WHERE p.item = t.item
                ORDER BY p.bot, p.at, p.rowid LIMIT 1)
        FROM item_people t GROUP BY t.item HAVING max(t.leads) = 0);
END;

-- What somebody handed in for a task, and what was said of it. `files` is a JSON list.
CREATE TABLE deliveries (
    id TEXT PRIMARY KEY,
    item TEXT NOT NULL REFERENCES items (id) ON DELETE CASCADE,
    who TEXT NOT NULL,
    bot INTEGER NOT NULL,
    text TEXT NOT NULL,
    files TEXT NOT NULL,
    at INTEGER NOT NULL,
    -- NULL while it waits; 1 approved, 0 sent back.
    approved INTEGER,
    why TEXT NOT NULL DEFAULT ''
) STRICT;
CREATE INDEX deliveries_of_item ON deliveries (item, at);

-- What a person may spend in a month, and the month they were last said to have reached it.
CREATE TABLE person_limits (
    person TEXT PRIMARY KEY REFERENCES people (id) ON DELETE CASCADE,
    month_usd REAL NOT NULL,
    told INTEGER NOT NULL DEFAULT 0
) STRICT, WITHOUT ROWID;

-- A link may wait for a yes, and who made it is told when somebody comes in by it.
ALTER TABLE invitations ADD COLUMN asks INTEGER NOT NULL DEFAULT 0;
ALTER TABLE invitations ADD COLUMN made_by TEXT;
-- When whoever decides was last told of somebody waiting at it.
ALTER TABLE invitations ADD COLUMN told_at INTEGER NOT NULL DEFAULT 0;

-- Who opened a link that waits for a yes. They are nobody until then: only the hash of the token
-- their browser holds is kept.
CREATE TABLE join_requests (
    id TEXT PRIMARY KEY,
    invitation TEXT NOT NULL REFERENCES invitations (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    token_hash BLOB NOT NULL UNIQUE,
    browser TEXT NOT NULL,
    at INTEGER NOT NULL,
    ends_at INTEGER NOT NULL
) STRICT;
CREATE INDEX join_requests_of ON join_requests (invitation);
