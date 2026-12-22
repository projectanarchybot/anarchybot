-- What the person chose about the terminal in the browser. Absent while they chose nothing: it is
-- then on when the server is reached only from its own machine.
ALTER TABLE settings ADD COLUMN terminal INTEGER;
