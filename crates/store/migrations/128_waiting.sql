-- The requests each message of a chat holds: while several wait, one message is changed to show
-- them all instead of another being sent.
CREATE TABLE chat_waiting (
    seq INTEGER PRIMARY KEY,
    way TEXT NOT NULL,
    chat TEXT NOT NULL,
    message_id TEXT NOT NULL,
    approval_id TEXT NOT NULL REFERENCES approvals (id) ON DELETE CASCADE,
    -- Whether its buttons were shown to this chat.
    pressable INTEGER NOT NULL,
    UNIQUE (way, chat, approval_id)
) STRICT;
