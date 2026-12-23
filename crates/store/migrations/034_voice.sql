-- What was understood in a recording, and the message it is the voice of when the person spoke
-- it instead of writing it.
ALTER TABLE attachments ADD COLUMN heard TEXT;
ALTER TABLE attachments ADD COLUMN said_in TEXT;
