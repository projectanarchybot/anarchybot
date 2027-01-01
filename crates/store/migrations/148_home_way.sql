-- The computer of the account whose internet a profile of the browser goes out by: the key the
-- account knows it by, what the person calls it, and whether to go out from here while it does not
-- answer.
ALTER TABLE browser_profiles ADD COLUMN home TEXT;
ALTER TABLE browser_profiles ADD COLUMN home_name TEXT;
ALTER TABLE browser_profiles ADD COLUMN home_or_here INTEGER NOT NULL DEFAULT 0;
