-- The extension of a person's browser is a device of its own, listed and ended with the others.
-- Its key opens only the door of the extension, never the screen of the program.
ALTER TABLE browsers ADD COLUMN extension INTEGER NOT NULL DEFAULT 0;
