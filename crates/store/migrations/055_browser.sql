-- The browser of the bots: its profiles, what was taught by showing, and where advertising is
-- fetched too.

-- The first is what there always was. Each has its cookies and all else apart.
CREATE TABLE browser_profiles (
    id TEXT PRIMARY KEY NOT NULL,
    -- Empty in the first until a person names it.
    name TEXT NOT NULL,
    color TEXT NOT NULL,
    owner TEXT NOT NULL,
    -- One of its person alone: nobody else sees, uses or names it.
    private INTEGER NOT NULL,
    -- The address it goes out by, as "https://host:port", with its name and sealed password.
    proxy TEXT,
    proxy_user TEXT,
    -- Whether that address may be on the computer of the server or its network.
    proxy_local INTEGER NOT NULL DEFAULT 0,
    nonce BLOB,
    value BLOB
) STRICT, WITHOUT ROWID;

INSERT INTO browser_profiles (id, name, color, owner, private)
VALUES ('first', '', 'blue', 'owner', 0);

-- A bot not named here uses the first.
CREATE TABLE browser_profile_agents (
    agent_id TEXT PRIMARY KEY NOT NULL REFERENCES agents (id) ON DELETE CASCADE,
    profile_id TEXT NOT NULL REFERENCES browser_profiles (id) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

-- What a person taught a bot to do in its browser.
CREATE TABLE browser_taught (
    id TEXT PRIMARY KEY NOT NULL,
    agent_id TEXT NOT NULL REFERENCES agents (id) ON DELETE CASCADE,
    owner TEXT NOT NULL,
    name TEXT NOT NULL,
    -- JSON of the steps.
    steps TEXT NOT NULL,
    created_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE browser_whole (
    site TEXT PRIMARY KEY NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TRIGGER browser_without_person AFTER UPDATE OF removed_at ON people
WHEN new.removed_at IS NOT NULL
BEGIN
    DELETE FROM browser_profiles WHERE owner = new.id AND id <> 'first';
    DELETE FROM browser_taught WHERE owner = new.id;
END;
