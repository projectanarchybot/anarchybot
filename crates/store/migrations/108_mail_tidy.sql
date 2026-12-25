-- The e-mail tidied and the calendar: the rules that separate what arrives, the invitations that
-- wait for an answer and who may be told whether a person is free. Folders and stars are kept by
-- the server of the mail, not here.

CREATE TABLE mail_rules (
    id TEXT PRIMARY KEY,
    person_id TEXT NOT NULL,
    -- A part of who it is from, and a part of its words. One of the two is not empty.
    sender TEXT NOT NULL,
    word TEXT NOT NULL,
    folder TEXT NOT NULL,
    created_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX mail_rules_of ON mail_rules (person_id, created_at);

-- What a rule already moved, so that one the person moves back stays where they put it.
CREATE TABLE mail_ruled (
    account_id TEXT NOT NULL REFERENCES mail_accounts (id) ON DELETE CASCADE,
    message_id TEXT NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY (account_id, message_id)
) STRICT, WITHOUT ROWID;

-- The events with guests, found by the name an answer by mail gives them.
CREATE TABLE calendar_invites (
    person_id TEXT NOT NULL,
    uid TEXT NOT NULL,
    source_id TEXT NOT NULL REFERENCES calendar_sources (id) ON DELETE CASCADE,
    href TEXT NOT NULL,
    PRIMARY KEY (person_id, uid)
) STRICT, WITHOUT ROWID;

-- Who a person lets be told whether they are free. Nobody, until they choose.
CREATE TABLE free_busy (
    owner_id TEXT NOT NULL,
    viewer_id TEXT NOT NULL,
    PRIMARY KEY (owner_id, viewer_id)
) STRICT, WITHOUT ROWID;
