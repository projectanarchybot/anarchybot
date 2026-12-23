-- Where the person stopped, in two lines for them, written with the summary of a session, and the
-- last message it covers.
ALTER TABLE sessions ADD COLUMN recap TEXT;
ALTER TABLE sessions ADD COLUMN recap_upto INTEGER NOT NULL DEFAULT 0;

-- The message that seemed to be of another subject: offered once in a conversation, ever. It
-- waits, unanswered, while the offer is open.
ALTER TABLE conversations ADD COLUMN offered TEXT;
ALTER TABLE conversations ADD COLUMN offer_open INTEGER NOT NULL DEFAULT 0;

-- The conversation this one was separated from, and the two lines it took from it.
ALTER TABLE conversations ADD COLUMN came_from TEXT;
ALTER TABLE conversations ADD COLUMN carried TEXT;
