-- Who heard "not yet" and waits for something to change. A bot notes it, and whatever is said to
-- them leaves only with the yes of the person whose conversation it was.
CREATE TABLE left_waiting (
    id TEXT PRIMARY KEY,
    person TEXT NOT NULL,
    agent_id TEXT NOT NULL REFERENCES agents (id),
    conversation_id TEXT NOT NULL REFERENCES conversations (id),
    -- Where it was noted, so that a card can be raised with no turn going on.
    turn INTEGER NOT NULL,
    message_id TEXT NOT NULL,
    who TEXT NOT NULL,
    -- 'mail', 'chat', or '' when the person has to send it themself.
    way TEXT NOT NULL,
    -- An e-mail address, or the person of the house whose chat it is.
    address TEXT NOT NULL,
    what TEXT NOT NULL,
    -- The thing or the row of a table whose change is awaited. '' when only words say it.
    linked TEXT NOT NULL,
    -- 'waiting', 'told', or 'stopped': who asked not to be written to is kept to hold to it.
    state TEXT NOT NULL,
    -- What is to be said to them, and the request that holds it while it waits for the yes.
    words TEXT NOT NULL,
    card TEXT,
    until_at INTEGER NOT NULL,
    created_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX left_waiting_by_agent ON left_waiting (agent_id, person);
CREATE INDEX left_waiting_by_linked ON left_waiting (linked) WHERE linked <> '';
CREATE INDEX left_waiting_by_card ON left_waiting (card) WHERE card IS NOT NULL;
