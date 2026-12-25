-- What holds things back for a person: the ceilings of the card they keep, what was paid with it
-- and the words they want hidden.

-- In cents of `currency`; NULL is no ceiling.
ALTER TABLE cards ADD COLUMN currency TEXT NOT NULL DEFAULT 'BRL';
ALTER TABLE cards ADD COLUMN each_limit INTEGER;
ALTER TABLE cards ADD COLUMN day_limit INTEGER;

-- One row for each purchase the person said yes to, by its request, so that it is counted once
-- and can be given back. `cents` is NULL when the page did not say how much.
CREATE TABLE card_spending (
    approval_id TEXT PRIMARY KEY NOT NULL,
    owner TEXT NOT NULL,
    -- The date where the person is, as YYYY-MM-DD.
    day TEXT NOT NULL,
    cents INTEGER
) STRICT, WITHOUT ROWID;

CREATE TABLE hidden_words (
    owner TEXT NOT NULL,
    -- In small letters.
    word TEXT NOT NULL,
    added_at INTEGER NOT NULL,
    PRIMARY KEY (owner, word)
) STRICT, WITHOUT ROWID;
