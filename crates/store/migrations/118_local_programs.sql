-- A connector that is a program of this computer, spoken to by its input and output: the words of
-- the command, as JSON. One that leads to an address has none, and a program has no address. It
-- stays on the machine where the person said yes to it, and moves to no other.
ALTER TABLE connectors ADD COLUMN program TEXT;
