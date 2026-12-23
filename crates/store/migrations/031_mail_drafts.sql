-- What a screen of the e-mail says of a draft and of what waits: who wrote it, which message it
-- answers, and what the person calls who they wrote to.

-- The id of the message answered, as the lists tell it, to show it beside the draft.
ALTER TABLE mail_drafts ADD COLUMN answers TEXT;
-- The agent who wrote it last, and the conversation where it did: absent for one of the person's.
ALTER TABLE mail_drafts ADD COLUMN agent_id TEXT;
ALTER TABLE mail_drafts ADD COLUMN conversation_id TEXT;

-- The name written beside the address of who was written to, '' when there is none.
ALTER TABLE mail_awaited ADD COLUMN name TEXT NOT NULL DEFAULT '';
