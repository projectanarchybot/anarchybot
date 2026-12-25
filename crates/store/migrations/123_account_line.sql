-- The accounts of each tool wait their turn in the order the person keeps. Those there are keep
-- the order they were shown in: the first one, then by name.
ALTER TABLE accounts ADD COLUMN position INTEGER NOT NULL DEFAULT 0;
UPDATE accounts SET position = line.place
    FROM (SELECT id, row_number() OVER (PARTITION BY engine ORDER BY id <> engine, name, id)
        AS place FROM accounts) AS line
    WHERE accounts.id = line.id;

-- On a key that went on by itself at a limit: the account it gives the place back to once that
-- one has room again.
ALTER TABLE accounts ADD COLUMN return_to TEXT;
