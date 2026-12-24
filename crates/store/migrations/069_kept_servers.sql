-- The other servers a person keeps, to go to from this one: a name and an address, and nothing
-- that opens them.
CREATE TABLE kept_servers (
    id TEXT PRIMARY KEY,
    person TEXT NOT NULL,
    name TEXT NOT NULL,
    address TEXT NOT NULL,
    at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX kept_servers_by_person ON kept_servers (person, at);
