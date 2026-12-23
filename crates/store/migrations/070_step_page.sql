-- A step of the browser or of a site, whose target quotes the page.
ALTER TABLE steps ADD COLUMN page INTEGER NOT NULL DEFAULT 0;
