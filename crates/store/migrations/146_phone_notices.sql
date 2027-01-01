-- What the phone of a person announced, of the apps they picked. A row, with its text, goes after
-- the days the person sees it; what it became stays as the thing it is.
CREATE TABLE phone_notices (
    seq INTEGER PRIMARY KEY,
    person_id TEXT NOT NULL,
    -- Given by the phone, the same each time it sends the same notice.
    key TEXT NOT NULL,
    app TEXT NOT NULL,
    title TEXT NOT NULL,
    text TEXT NOT NULL,
    at INTEGER NOT NULL,
    -- The amount of a purchase, to know it again when another app tells of it.
    mark TEXT,
    became TEXT,
    item_id TEXT,
    UNIQUE (person_id, key)
) STRICT;

CREATE INDEX phone_notices_by_time ON phone_notices (person_id, at);
