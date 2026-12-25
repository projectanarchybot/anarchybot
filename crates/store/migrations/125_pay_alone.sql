-- What a person lets a bot pay for without asking. Each person chooses for each bot, as the card
-- and the accounts of sites it pays with are theirs. No row: paying is asked.

CREATE TABLE pay_alone (
    agent_id TEXT NOT NULL REFERENCES agents (id) ON DELETE CASCADE,
    person TEXT NOT NULL,
    -- In cents of the currency.
    each_limit INTEGER NOT NULL CHECK (each_limit > 0),
    day_limit INTEGER NOT NULL CHECK (day_limit > 0),
    currency TEXT NOT NULL,
    -- JSON of the only sites. Empty: any.
    sites TEXT NOT NULL,
    -- The code on the back of the card kept, sealed. Present only while the bot may use that card.
    nonce BLOB,
    value BLOB,
    PRIMARY KEY (agent_id, person)
) STRICT, WITHOUT ROWID;

-- What was counted before each press, for the ceiling of a day.
CREATE TABLE pay_alone_spending (
    id TEXT PRIMARY KEY NOT NULL,
    agent_id TEXT NOT NULL REFERENCES agents (id) ON DELETE CASCADE,
    person TEXT NOT NULL,
    -- The date where the person is, as YYYY-MM-DD.
    day TEXT NOT NULL,
    cents INTEGER NOT NULL,
    site TEXT NOT NULL,
    turn_id INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX pay_alone_spending_of_a_day ON pay_alone_spending (agent_id, person, day);

-- The code is of one card: whatever happens to the card takes it.
CREATE TRIGGER pay_alone_with_a_new_card AFTER INSERT ON cards
BEGIN
    UPDATE pay_alone SET nonce = NULL, value = NULL WHERE person = new.owner;
END;

CREATE TRIGGER pay_alone_with_another_card AFTER UPDATE OF value ON cards
BEGIN
    UPDATE pay_alone SET nonce = NULL, value = NULL WHERE person = new.owner;
END;

CREATE TRIGGER pay_alone_without_card AFTER DELETE ON cards
BEGIN
    UPDATE pay_alone SET nonce = NULL, value = NULL WHERE person = old.owner;
END;

CREATE TRIGGER pay_alone_without_person AFTER UPDATE OF removed_at ON people
WHEN new.removed_at IS NOT NULL
BEGIN
    DELETE FROM pay_alone WHERE person = new.id;
    DELETE FROM pay_alone_spending WHERE person = new.id;
END;
