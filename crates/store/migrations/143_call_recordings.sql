-- What makes a file the recording of a call: a JSON of the bot and when it began. It is shown as a
-- recording, is told to no bot and goes with no message.
ALTER TABLE attachments ADD COLUMN recorded TEXT;
