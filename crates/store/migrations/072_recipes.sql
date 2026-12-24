-- What a routine learned to do without its bot: the steps, which only read, and what its page
-- says of it.
CREATE TABLE routine_recipes (
    routine_id TEXT PRIMARY KEY REFERENCES routines (id) ON DELETE CASCADE,
    -- Tells one recipe from the next, so that a run begun by one never writes over another.
    id TEXT NOT NULL,
    -- trial, active, left or undone.
    state TEXT NOT NULL,
    -- JSON of the steps and of what they last saw.
    kept TEXT NOT NULL,
    -- JSON of what the page of the routine shows.
    shown TEXT NOT NULL
) STRICT, WITHOUT ROWID;
