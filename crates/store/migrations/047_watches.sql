-- A routine that watches something, what a run of it found, for the card under its answer, and the
-- files a bot made and delivered in a conversation.

-- What is watched and for what. What was seen last goes on in `check_seen`.
ALTER TABLE routines ADD COLUMN watch TEXT;

ALTER TABLE routine_runs ADD COLUMN news TEXT;
CREATE INDEX routine_runs_with_news ON routine_runs (turn) WHERE news IS NOT NULL;

-- The answer a file was delivered with, and where what it says came from. NULL: the person's.
ALTER TABLE attachments ADD COLUMN made TEXT;
