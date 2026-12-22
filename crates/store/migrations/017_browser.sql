-- A browser of its own for an agent. Off for every agent there is.
ALTER TABLE agents ADD COLUMN tool_browser INTEGER NOT NULL DEFAULT 0;
