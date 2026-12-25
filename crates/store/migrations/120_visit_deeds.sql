-- What somebody helping with the server changed, told apart from what the bots did for a person.
CREATE TABLE visit_deeds (
    seq INTEGER PRIMARY KEY,
    kind TEXT NOT NULL,
    at INTEGER NOT NULL
) STRICT;
