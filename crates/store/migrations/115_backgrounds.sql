-- The background each person chose for their menu. A person who chose nothing has no row, and
-- the screen's own choice stands.
CREATE TABLE backgrounds (
    person TEXT PRIMARY KEY,
    way TEXT NOT NULL,
    scene TEXT NOT NULL,
    -- Day and night by the clock of the device, instead of by the theme.
    hour INTEGER NOT NULL CHECK (hour IN (0, 1)),
    daily INTEGER NOT NULL CHECK (daily IN (0, 1)),
    plain INTEGER NOT NULL CHECK (plain IN (0, 1))
) STRICT, WITHOUT ROWID;

-- The photo a person gave for it: made small by their browser, with nothing the camera wrote.
CREATE TABLE background_photos (
    person TEXT PRIMARY KEY,
    -- The colour of the menu under it, which the browser worked out.
    color TEXT NOT NULL,
    -- When it was kept, so that another photo is another address.
    taken INTEGER NOT NULL,
    photo BLOB NOT NULL
) STRICT;
