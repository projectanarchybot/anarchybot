-- What the browser keeps of a bot, a person or a profile that was removed is erased from disk.
-- A bot and a person stay in their tables as removed; a profile leaves only its id here, so that
-- its folders are still known when the program stopped before erasing them.
CREATE TABLE browser_profiles_gone (
    id TEXT PRIMARY KEY NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TRIGGER browser_profile_gone AFTER DELETE ON browser_profiles
BEGIN
    INSERT OR IGNORE INTO browser_profiles_gone (id) VALUES (old.id);
END;

CREATE TRIGGER browser_without_bot AFTER UPDATE OF removed_at ON agents
WHEN new.removed_at IS NOT NULL
BEGIN
    DELETE FROM browser_profile_agents WHERE agent_id = new.id;
    DELETE FROM browser_taught WHERE agent_id = new.id;
END;

DELETE FROM browser_profile_agents
WHERE agent_id IN (SELECT id FROM agents WHERE removed_at IS NOT NULL);
DELETE FROM browser_taught
WHERE agent_id IN (SELECT id FROM agents WHERE removed_at IS NOT NULL);

-- The tidying of the memory can be monthly, and remembers what it compared last, so that nothing
-- is asked again of what did not change.
ALTER TABLE memory_tidying ADD COLUMN monthly INTEGER NOT NULL DEFAULT 0;
ALTER TABLE memory_tidying ADD COLUMN compared BLOB;
