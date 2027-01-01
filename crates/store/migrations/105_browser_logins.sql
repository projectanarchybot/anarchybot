-- Whether a bot asks before each use of a password, and when one last wrote it, which bot and
-- where.
ALTER TABLE site_passwords ADD COLUMN ask_each INTEGER NOT NULL DEFAULT 0;
ALTER TABLE site_passwords ADD COLUMN used_at INTEGER;
ALTER TABLE site_passwords ADD COLUMN used_bot TEXT;
ALTER TABLE site_passwords ADD COLUMN used_in TEXT;

-- The sites each folder of the browser was seen signed in to: names and times, never what a
-- cookie holds. `profile` is the name of the folder.
CREATE TABLE browser_logins (
    profile TEXT NOT NULL,
    site TEXT NOT NULL,
    since INTEGER NOT NULL,
    used_at INTEGER NOT NULL,
    PRIMARY KEY (profile, site)
) STRICT, WITHOUT ROWID;

-- The addresses each person opened by writing them in the browser of the bots.
CREATE TABLE browser_visits (
    person TEXT NOT NULL,
    address TEXT NOT NULL,
    times INTEGER NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY (person, address)
) STRICT, WITHOUT ROWID;

CREATE TRIGGER browser_of_who_left
    AFTER UPDATE OF removed_at ON people WHEN new.removed_at IS NOT NULL
BEGIN
    DELETE FROM browser_visits WHERE person = new.id;
    DELETE FROM browser_logins WHERE substr(profile, -length(new.id) - 1) = '@' || new.id;
END;
