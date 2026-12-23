-- What a screen of the e-mail says of a draft and of what waits: who wrote it, which message it
-- answers, and what the person calls who they wrote to.

-- The id of the message answered, as the lists tell it, to show it beside the draft.
ALTER TABLE mail_drafts ADD COLUMN answers TEXT;
-- The agent who wrote it last, and the conversation where it did: absent for one of the person's.
ALTER TABLE mail_drafts ADD COLUMN agent_id TEXT;
ALTER TABLE mail_drafts ADD COLUMN conversation_id TEXT;

-- The name written beside the address of who was written to, '' when there is none.
ALTER TABLE mail_awaited ADD COLUMN name TEXT NOT NULL DEFAULT '';

-- The main assistants reached both without being allowed: from here on the switch tells the truth,
-- and theirs starts on.
UPDATE agents SET tool_calendar = 1, tool_mail = 1
WHERE id IN (SELECT assistant_id FROM preferences WHERE assistant_id IS NOT NULL);
