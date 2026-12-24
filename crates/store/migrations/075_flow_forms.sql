-- A flow that begins when someone fills a form opened by a link.

CREATE TABLE flow_forms (
    flow_id TEXT PRIMARY KEY REFERENCES flows (id) ON DELETE CASCADE,
    -- Whom what arrives is of: who turned it on last.
    person_id TEXT NOT NULL,
    title TEXT NOT NULL,
    line TEXT NOT NULL,
    -- JSON of the questions, in order.
    questions TEXT NOT NULL,
    receiving INTEGER NOT NULL DEFAULT 0,
    per_day INTEGER NOT NULL,
    -- The token of the link is kept as a hash, by which the public page finds the form, and sealed,
    -- so that who keeps the form is shown the link again.
    token TEXT UNIQUE,
    token_nonce BLOB,
    token_sealed BLOB
) STRICT;

-- What arrived in the last day: for the ceiling of a day and to count the same answers once.
CREATE TABLE flow_form_arrivals (
    flow_id TEXT NOT NULL REFERENCES flow_forms (flow_id) ON DELETE CASCADE,
    at INTEGER NOT NULL,
    digest TEXT NOT NULL
) STRICT;

CREATE INDEX flow_form_arrivals_of ON flow_form_arrivals (flow_id, at);

-- What a form brought, shown as a card in the place of the words the bots read.
ALTER TABLE messages ADD COLUMN form TEXT;
