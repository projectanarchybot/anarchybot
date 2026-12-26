-- What a person closed or keeps out of their own lists.

-- Who closed the card of the first steps.
CREATE TABLE first_steps_closed (
    person TEXT PRIMARY KEY
) STRICT, WITHOUT ROWID;

-- A model as the lists name it, the program ahead of it, that a person does not want to see.
CREATE TABLE hidden_models (
    person TEXT NOT NULL,
    model TEXT NOT NULL,
    PRIMARY KEY (person, model)
) STRICT, WITHOUT ROWID;
