-- A deleted conversation keeps its row, emptied: what it spent still counts, and a command sent
-- again cannot bring it back.
ALTER TABLE conversations ADD COLUMN removed_at INTEGER;
