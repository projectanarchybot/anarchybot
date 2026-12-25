-- Who goes first when every place is taken, and what never stays stuck.

-- 0 asked in a call, 1 by a person in a conversation, 2 by a flow or an automation, 3 by a
-- routine. Absent until the turn is first looked at, and again when more is asked of it.
ALTER TABLE turns ADD COLUMN rank INTEGER;
-- Since when it has been going on by itself after a limit of the account.
ALTER TABLE turns ADD COLUMN held_since INTEGER;
-- The most a run may take, in minutes; absent for the usual hour.
ALTER TABLE routines ADD COLUMN max_minutes INTEGER;

-- All that says who goes next is in it, so that a long line is read without opening its turns.
-- Only those in line are in it.
CREATE INDEX turns_in_line ON turns (
    rank, conversation_id, agent_id, asked, aside, queued_at, resets_at, asker, run, state
) WHERE state = 'queued';
