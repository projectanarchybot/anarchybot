-- Plans that clash, and a routine with a model of its own.

-- What entered or changed in an agenda and was not yet looked at for a clash. The database fills
-- it, so that no way of writing an agenda is missed. The triggers delete before they insert: the
-- conflict clause of the statement that fires one would take the place of an `OR REPLACE`. `ref`
-- is `e` and the number of an event, or `i` and the id of a thing.
CREATE TABLE clash_looks (
    ref TEXT PRIMARY KEY,
    person_id TEXT NOT NULL,
    -- Not looked at before this, while the person cannot be offered anything.
    not_before INTEGER NOT NULL DEFAULT 0
) STRICT, WITHOUT ROWID;

CREATE INDEX clash_looks_due ON clash_looks (not_before);

-- The pairs a person was already told of, which are never told again.
CREATE TABLE clashes_told (
    person_id TEXT NOT NULL,
    pair TEXT NOT NULL,
    PRIMARY KEY (person_id, pair)
) STRICT, WITHOUT ROWID;

CREATE TRIGGER events_to_look AFTER INSERT ON calendar_objects BEGIN
    DELETE FROM clash_looks WHERE ref = 'e' || new.seq;
    INSERT INTO clash_looks (ref, person_id)
        SELECT 'e' || new.seq, person_id FROM calendar_sources WHERE id = new.source_id;
END;

CREATE TRIGGER events_to_look_again AFTER UPDATE OF text ON calendar_objects
WHEN old.text IS NOT new.text BEGIN
    DELETE FROM clash_looks WHERE ref = 'e' || new.seq;
    INSERT INTO clash_looks (ref, person_id)
        SELECT 'e' || new.seq, person_id FROM calendar_sources WHERE id = new.source_id;
END;

-- Of the things, an appointment with an hour is in the agenda of whose it is.
CREATE TRIGGER appointments_to_look AFTER INSERT ON items
WHEN new.kind = 'appointment' AND new.due_at IS NOT NULL AND new.owner IS NOT NULL
    AND new.done_at IS NULL BEGIN
    DELETE FROM clash_looks WHERE ref = 'i' || new.id;
    INSERT INTO clash_looks (ref, person_id) VALUES ('i' || new.id, new.owner);
END;

CREATE TRIGGER appointments_to_look_again AFTER UPDATE OF due_at, data, owner, done_at ON items
WHEN new.kind = 'appointment' AND new.due_at IS NOT NULL AND new.owner IS NOT NULL
    AND new.done_at IS NULL
    AND (old.due_at IS NOT new.due_at OR old.data IS NOT new.data
        OR old.owner IS NOT new.owner OR old.done_at IS NOT new.done_at) BEGIN
    DELETE FROM clash_looks WHERE ref = 'i' || new.id;
    INSERT INTO clash_looks (ref, person_id) VALUES ('i' || new.id, new.owner);
END;

-- Minutes the person says the road between two places takes. NULL: they never said.
ALTER TABLE people ADD COLUMN road_minutes INTEGER;

-- A model of its own for the runs of a routine. NULL: that of its bot.
ALTER TABLE routines ADD COLUMN model_engine TEXT;
ALTER TABLE routines ADD COLUMN model TEXT;
