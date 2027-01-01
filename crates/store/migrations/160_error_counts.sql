-- How many errors of each code there were on each day of UTC, and under which version of the
-- program. Numbers alone: never a message, what was being done or who did it.
CREATE TABLE error_counts (
    day INTEGER NOT NULL,
    version TEXT NOT NULL,
    code INTEGER NOT NULL,
    count INTEGER NOT NULL,
    PRIMARY KEY (day, version, code)
) STRICT, WITHOUT ROWID;
