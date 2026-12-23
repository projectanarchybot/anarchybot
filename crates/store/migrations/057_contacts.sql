-- What each person does with their own contacts: a bot or a group whose notices they turned
-- off, and the folder they keep a bot in. Neither changes anything for the others.

CREATE TABLE mutes (
    person TEXT NOT NULL,
    -- A bot or a group.
    id TEXT NOT NULL,
    kind TEXT NOT NULL,
    -- NULL is for good.
    until INTEGER,
    PRIMARY KEY (person, id)
) STRICT, WITHOUT ROWID;

CREATE TABLE bot_folders (
    person TEXT NOT NULL,
    agent_id TEXT NOT NULL,
    folder_id TEXT NOT NULL REFERENCES conversation_folders (id) ON DELETE CASCADE,
    PRIMARY KEY (person, agent_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX bot_folders_of_folder ON bot_folders (folder_id);

CREATE TRIGGER contacts_without_bot AFTER UPDATE OF removed_at ON agents
WHEN new.removed_at IS NOT NULL
BEGIN
    DELETE FROM mutes WHERE id = new.id;
    DELETE FROM bot_folders WHERE agent_id = new.id;
END;

CREATE TRIGGER contacts_without_group AFTER UPDATE OF removed_at ON conversations
WHEN new.removed_at IS NOT NULL
BEGIN
    DELETE FROM mutes WHERE id = new.id;
END;

CREATE TRIGGER contacts_without_conversation AFTER DELETE ON conversations
BEGIN
    DELETE FROM mutes WHERE id = old.id;
END;

CREATE TRIGGER contacts_without_person AFTER UPDATE OF removed_at ON people
WHEN new.removed_at IS NOT NULL
BEGIN
    DELETE FROM mutes WHERE person = new.id;
    DELETE FROM bot_folders WHERE person = new.id;
END;
