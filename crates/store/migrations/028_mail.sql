-- The e-mail accounts of a person, the drafts they see before anything is sent, the messages sent
-- that wait for an answer and where a message moved from. No body of a message that arrived is kept.

-- Whether an agent reaches the e-mail of whoever asks. The main assistant does without it.
ALTER TABLE agents ADD COLUMN tool_mail INTEGER NOT NULL DEFAULT 0;

CREATE TABLE mail_accounts (
    id TEXT PRIMARY KEY,
    person_id TEXT NOT NULL,
    name TEXT NOT NULL COLLATE NOCASE,
    address TEXT NOT NULL,
    user TEXT NOT NULL,
    imap_host TEXT NOT NULL,
    imap_port INTEGER NOT NULL,
    smtp_host TEXT NOT NULL,
    smtp_port INTEGER NOT NULL,
    password_nonce BLOB NOT NULL,
    password BLOB NOT NULL,
    -- What is new in the inbox is what comes after this, while the server keeps the numbering.
    uid_validity INTEGER,
    last_uid INTEGER,
    error TEXT,
    UNIQUE (person_id, name)
) STRICT, WITHOUT ROWID;

CREATE TABLE mail_drafts (
    id TEXT PRIMARY KEY,
    person_id TEXT NOT NULL,
    account_id TEXT NOT NULL REFERENCES mail_accounts (id) ON DELETE CASCADE,
    -- JSON: to, cc and bcc.
    recipients TEXT NOT NULL,
    subject TEXT NOT NULL,
    text TEXT NOT NULL,
    in_reply_to TEXT,
    -- JSON list of message ids.
    refs TEXT NOT NULL,
    changed_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

-- A message sent that is to be chased when nobody answers it by then. Gone once it is.
CREATE TABLE mail_awaited (
    account_id TEXT NOT NULL REFERENCES mail_accounts (id) ON DELETE CASCADE,
    message_id TEXT NOT NULL,
    recipient TEXT NOT NULL,
    subject TEXT NOT NULL,
    sent_at INTEGER NOT NULL,
    chase_at INTEGER NOT NULL,
    PRIMARY KEY (account_id, message_id)
) STRICT, WITHOUT ROWID;

-- Where a message was moved from, to move it back.
CREATE TABLE mail_moves (
    account_id TEXT NOT NULL REFERENCES mail_accounts (id) ON DELETE CASCADE,
    message_id TEXT NOT NULL,
    from_folder TEXT NOT NULL,
    to_folder TEXT NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY (account_id, message_id)
) STRICT, WITHOUT ROWID;
