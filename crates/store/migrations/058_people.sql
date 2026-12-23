-- Who sees and does what. `owner` follows the one rule of the things: a person, or NULL for
-- everybody. What was there before stays NULL, so it goes on being seen by who saw it. What is
-- made from now on is of the person it is made for when they keep to themselves, and of
-- everybody, as before, when they were already in.

ALTER TABLE conversations ADD COLUMN owner TEXT;
ALTER TABLE conversation_folders ADD COLUMN owner TEXT;
ALTER TABLE memory_pages ADD COLUMN owner TEXT;
ALTER TABLE skill_proposals ADD COLUMN owner TEXT;
ALTER TABLE routines ADD COLUMN owner TEXT;

-- A bot: whose it is (NULL: from before people had their own) and who uses it.
ALTER TABLE agents ADD COLUMN owner TEXT;
ALTER TABLE agents ADD COLUMN audience TEXT NOT NULL DEFAULT 'everybody'
    CHECK (audience IN ('mine', 'everybody', 'chosen'));

-- Who uses a bot besides its owner, when they are chosen one by one.
CREATE TABLE agent_people (
    agent_id TEXT NOT NULL REFERENCES agents (id),
    person_id TEXT NOT NULL,
    changes INTEGER NOT NULL,
    PRIMARY KEY (agent_id, person_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX agent_people_by_person ON agent_people (person_id);

-- A name is one for whoever sees the bots: what another keeps to themselves does not take it.
DROP INDEX agents_by_name;
CREATE UNIQUE INDEX agents_by_name ON agents (name, ifnull(owner, '')) WHERE removed_at IS NULL;

-- A role with a name: a set of what exists. Its level and `answers` are copied to who has it,
-- so that asking what a person may do reads one row.
CREATE TABLE roles (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('viewer', 'member', 'admin')),
    answers INTEGER NOT NULL,
    -- JSON list of the bots they talk to. NULL: every bot they may use.
    bots TEXT,
    made_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

ALTER TABLE people ADD COLUMN role_id TEXT;
ALTER TABLE people ADD COLUMN answers INTEGER NOT NULL DEFAULT 1;

-- Whether what a person makes is theirs alone, as for whoever comes in from now on.
ALTER TABLE people ADD COLUMN keeps_private INTEGER NOT NULL DEFAULT 1;
UPDATE people SET keeps_private = 0;

-- What a person divides with the house, a bit for each: 1 shopping list, 2 calendar, 4 bills,
-- 8 spending. Who is already in goes on as it was, with the shopping list and what is marked as of
-- the house; who comes in begins with nothing divided.
ALTER TABLE people ADD COLUMN shares INTEGER NOT NULL DEFAULT 0;
UPDATE people SET shares = 3;

-- Who a thing is of, even while everybody sees it: what stops being divided goes back to them.
ALTER TABLE items ADD COLUMN author TEXT NOT NULL DEFAULT 'owner';
UPDATE items SET author = owner WHERE owner IS NOT NULL;
UPDATE items SET author =
    coalesce((SELECT id FROM people WHERE name = made_by AND name <> '' LIMIT 1), 'owner')
    WHERE owner IS NULL;

-- A link for several: how many it lets in, and how many it did.
ALTER TABLE invitations ADD COLUMN places INTEGER NOT NULL DEFAULT 1 CHECK (places > 0);
ALTER TABLE invitations ADD COLUMN used INTEGER NOT NULL DEFAULT 0;

-- A moment named after a thing is shown to who takes care of the installation: what another keeps
-- to themselves does not name one.
DROP TRIGGER restore_point_of_conversation;
CREATE TRIGGER restore_point_of_conversation AFTER UPDATE OF removed_at ON conversations
WHEN new.removed_at IS NOT NULL AND old.removed_at IS NULL AND old.title <> ''
    AND old.unkept_of IS NULL AND old.app_key IS NULL AND ifnull(old.owner, 'owner') = 'owner'
BEGIN
    INSERT INTO restore_points (at, name) VALUES (new.removed_at - 1, old.title);
END;

DROP TRIGGER restore_point_of_bot;
CREATE TRIGGER restore_point_of_bot AFTER UPDATE OF removed_at ON agents
WHEN new.removed_at IS NOT NULL AND old.removed_at IS NULL
    AND (old.audience = 'everybody' OR ifnull(old.owner, 'owner') = 'owner')
BEGIN
    INSERT INTO restore_points (at, name) VALUES (new.removed_at - 1, old.name);
END;
