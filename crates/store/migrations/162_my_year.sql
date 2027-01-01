-- What a person asked of their bots, by person and moment: the numbers of their profile read only
-- this. Holds every column they read, so that the table is left alone.

CREATE INDEX turns_by_asker ON turns (asker, ended_at, agent_id, cost_usd, started_at, unattended, asked)
    WHERE unattended = 0 AND asked = 0 AND started_at IS NOT NULL;
