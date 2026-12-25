-- An answer of a bot that somebody reported, kept for who takes care of the server. It goes with
-- the message it is about.
CREATE TABLE answer_reports (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    message INTEGER NOT NULL REFERENCES messages (seq) ON DELETE CASCADE,
    person TEXT NOT NULL,
    reason TEXT NOT NULL,
    note TEXT NOT NULL,
    at INTEGER NOT NULL,
    UNIQUE (message, person)
) STRICT;
