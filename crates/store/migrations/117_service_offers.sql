-- A service a bot put in a conversation for whoever asked, to be linked there.
CREATE TABLE service_offers (
    -- The answer it is under: one offer for each.
    message_id TEXT PRIMARY KEY REFERENCES messages (id) ON DELETE CASCADE,
    conversation_id TEXT NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    agent_id TEXT NOT NULL REFERENCES agents (id),
    person_id TEXT NOT NULL,
    -- Its key in the list of the store.
    service TEXT NOT NULL,
    -- linking: they pressed the button. later: they said not now. done: nothing left to do.
    state TEXT NOT NULL DEFAULT 'open' CHECK (state IN ('open', 'linking', 'later', 'done')),
    -- When it was last changed.
    at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX service_offers_of ON service_offers (person_id, service);
CREATE INDEX service_offers_in ON service_offers (conversation_id);
