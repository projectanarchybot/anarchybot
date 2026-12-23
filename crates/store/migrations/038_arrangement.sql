-- The order each person gave to their bots, their groups and the apps of the menu. A bot that is
-- pinned stays on top; a group is here only while pinned; an app only while it is in the menu.

CREATE TABLE arrangement (
    person TEXT NOT NULL,
    kind TEXT NOT NULL,
    -- A bot, a conversation or the key of an app, by the kind.
    id TEXT NOT NULL,
    place INTEGER NOT NULL,
    pinned INTEGER NOT NULL,
    PRIMARY KEY (person, kind, id)
) STRICT, WITHOUT ROWID;

CREATE TRIGGER arrangement_without_bot AFTER UPDATE OF removed_at ON agents
WHEN new.removed_at IS NOT NULL
BEGIN
    DELETE FROM arrangement WHERE kind = 'bot' AND id = new.id;
END;

CREATE TRIGGER arrangement_without_group AFTER UPDATE OF removed_at ON conversations
WHEN new.removed_at IS NOT NULL
BEGIN
    DELETE FROM arrangement WHERE kind = 'group' AND id = new.id;
END;

CREATE TRIGGER arrangement_without_conversation AFTER DELETE ON conversations
BEGIN
    DELETE FROM arrangement WHERE kind = 'group' AND id = old.id;
END;

CREATE TRIGGER arrangement_without_person AFTER UPDATE OF removed_at ON people
WHEN new.removed_at IS NOT NULL
BEGIN
    DELETE FROM arrangement WHERE person = new.id;
END;
