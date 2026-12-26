-- Silencing only what routines tell, and the reminder of what was not read.
ALTER TABLE mutes ADD COLUMN routines INTEGER NOT NULL DEFAULT 0;
ALTER TABLE settings ADD COLUMN remind_unread INTEGER NOT NULL DEFAULT 0;

-- The answers a person has not looked at yet. `due` is empty once the reminder went, so that
-- nothing more of that conversation is reminded until they look at it.
CREATE TABLE unread_notices (
    person TEXT NOT NULL,
    conversation_id TEXT NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL,
    due INTEGER,
    PRIMARY KEY (person, conversation_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX unread_notices_due ON unread_notices (due) WHERE due IS NOT NULL;
