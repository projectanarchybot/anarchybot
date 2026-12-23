-- The pages a bot keeps for a person, made of blocks of a closed list. One that is not kept is
-- only what a bot showed under a message, and goes with its conversation.

CREATE TABLE pages (
    id TEXT PRIMARY KEY NOT NULL,
    owner TEXT NOT NULL,
    agent_id TEXT NOT NULL,
    -- Where it was made or shown, while that conversation is there.
    conversation_id TEXT,
    title TEXT NOT NULL,
    icon TEXT NOT NULL,
    -- A JSON list of blocks.
    blocks TEXT NOT NULL,
    kept INTEGER NOT NULL,
    -- Whoever uses this server may look at it.
    everybody INTEGER NOT NULL DEFAULT 0,
    version INTEGER NOT NULL DEFAULT 1,
    changed_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX pages_by_owner ON pages (owner, changed_at);

-- What a page was before each change of its title or of a block.
CREATE TABLE page_versions (
    page_id TEXT NOT NULL REFERENCES pages (id) ON DELETE CASCADE,
    version INTEGER NOT NULL,
    title TEXT NOT NULL,
    blocks TEXT NOT NULL,
    PRIMARY KEY (page_id, version)
) STRICT, WITHOUT ROWID;

-- The link to look at a page from outside: only the hashes of its token and password.
CREATE TABLE page_links (
    page_id TEXT PRIMARY KEY NOT NULL REFERENCES pages (id) ON DELETE CASCADE,
    token TEXT NOT NULL UNIQUE,
    salt TEXT NOT NULL,
    password TEXT,
    until INTEGER NOT NULL,
    -- The page as it was when the link was made, without buttons.
    copy TEXT NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TRIGGER page_links_without_person AFTER UPDATE OF removed_at ON people
WHEN new.removed_at IS NOT NULL
BEGIN
    DELETE FROM page_links WHERE page_id IN (SELECT id FROM pages WHERE owner = new.id);
END;

CREATE TRIGGER arrangement_without_page AFTER DELETE ON pages
BEGIN
    DELETE FROM arrangement WHERE kind = 'made' AND id = old.id;
END;
