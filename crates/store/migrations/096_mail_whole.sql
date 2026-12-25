-- The whole e-mail: the signature and another address of an account, the files of a draft, a send
-- that waits to be undone, what a bot answered by itself and the mail not seen yet.
ALTER TABLE mail_accounts ADD COLUMN signature TEXT NOT NULL DEFAULT '';
ALTER TABLE mail_accounts ADD COLUMN other_address TEXT NOT NULL DEFAULT '';
ALTER TABLE mail_accounts ADD COLUMN use_other INTEGER NOT NULL DEFAULT 0;
ALTER TABLE mail_accounts ADD COLUMN unseen INTEGER NOT NULL DEFAULT 0;

-- A draft with a time to send is out of reach until it goes or is stopped.
ALTER TABLE mail_drafts ADD COLUMN unsigned INTEGER NOT NULL DEFAULT 0;
ALTER TABLE mail_drafts ADD COLUMN everyone TEXT NOT NULL DEFAULT '[]';
ALTER TABLE mail_drafts ADD COLUMN send_at INTEGER;
ALTER TABLE mail_drafts ADD COLUMN chase_days INTEGER;
ALTER TABLE mail_drafts ADD COLUMN leaving INTEGER NOT NULL DEFAULT 0;
ALTER TABLE mail_drafts ADD COLUMN failed TEXT;

CREATE TABLE mail_draft_files (
    draft_id TEXT NOT NULL REFERENCES mail_drafts (id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    name TEXT NOT NULL,
    content BLOB NOT NULL,
    PRIMARY KEY (draft_id, seq)
) STRICT;

CREATE TABLE mail_bot_sends (
    account_id TEXT NOT NULL REFERENCES mail_accounts (id) ON DELETE CASCADE,
    recipient TEXT NOT NULL,
    at INTEGER NOT NULL
) STRICT;

CREATE INDEX mail_bot_sends_of ON mail_bot_sends (account_id, recipient, at);
