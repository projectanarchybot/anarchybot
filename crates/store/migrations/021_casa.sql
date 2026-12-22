-- How the program treats each person, and the one of the team that is their assistant. A person
-- with no row has the simple mode and no assistant yet.
CREATE TABLE preferences (
    person_id TEXT PRIMARY KEY,
    -- Everything the program has, instead of the simple screens.
    advanced INTEGER NOT NULL DEFAULT 0 CHECK (advanced IN (0, 1)),
    assistant_id TEXT UNIQUE REFERENCES agents (id),
    -- The four below say how the assistant behaves with this person.
    calls_me TEXT NOT NULL DEFAULT '',
    manner TEXT NOT NULL DEFAULT 'close',
    length TEXT NOT NULL DEFAULT 'medium',
    remember TEXT NOT NULL DEFAULT '',
    -- A list in JSON.
    subjects TEXT NOT NULL DEFAULT '[]'
) STRICT, WITHOUT ROWID;

-- Whoever already uses the program goes on seeing what they saw.
INSERT INTO preferences (person_id, advanced)
SELECT 'owner', 1 WHERE EXISTS (SELECT 1 FROM conversations);
