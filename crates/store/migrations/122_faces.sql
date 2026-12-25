-- How a person is drawn: the colour of their initial, and the photo they gave. Who chose nothing
-- has no colour and no row, and is drawn as before.
ALTER TABLE people ADD COLUMN color TEXT;

-- Made small and square by their browser, with nothing the camera wrote.
CREATE TABLE person_photos (
    person TEXT PRIMARY KEY,
    -- When it was kept, so that another photo is another address.
    taken INTEGER NOT NULL,
    photo BLOB NOT NULL
) STRICT;
