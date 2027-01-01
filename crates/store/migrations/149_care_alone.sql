-- What the server does by itself in the calm hour. Off as it comes: updating the program and the
-- tools keeps the settings it already had.
ALTER TABLE settings ADD COLUMN care_alone INTEGER NOT NULL DEFAULT 0;
ALTER TABLE settings ADD COLUMN care_space INTEGER NOT NULL DEFAULT 0;
