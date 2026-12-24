-- A connector of the second kind, a service only looked at by its key: how the key goes and what
-- may be read, as JSON. NULL for one that is an MCP server.
ALTER TABLE connectors ADD COLUMN by_key TEXT;
