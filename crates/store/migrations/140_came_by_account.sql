-- The screen of the account lists the devices that came in through it, and no other.
ALTER TABLE browsers ADD COLUMN anywhere INTEGER NOT NULL DEFAULT 0;
