-- A request that is asked every time says so, for no screen to offer "always".
ALTER TABLE approvals ADD COLUMN each_time INTEGER NOT NULL DEFAULT 0;
