-- The second part of the call: work that goes on beside the talk, a picture shown in it, a
-- voice for each bot and a bot that calls the person.

-- A turn beside (`aside` 2) runs while its bot goes on talking in the same conversation, so only
-- the others are one at a time.
DROP INDEX turns_running;
CREATE UNIQUE INDEX turns_running ON turns (conversation_id, agent_id)
    WHERE state = 'running' AND aside < 2;

-- Asked for by a talk that does not wait: it takes the answer up on its next turn.
ALTER TABLE handoffs ADD COLUMN beside INTEGER NOT NULL DEFAULT 0;

-- Answered in a session that was let go, so that a picture is not paid for again: the next turn is
-- told what was answered.
ALTER TABLE turns ADD COLUMN forked INTEGER NOT NULL DEFAULT 0;
CREATE INDEX turns_forked ON turns (conversation_id) WHERE forked;

ALTER TABLE agents ADD COLUMN voice TEXT NOT NULL DEFAULT 'eve';

-- What a person marked to be called for: of a thing, who is called, and `rang` the time of it
-- already called for.
ALTER TABLE items ADD COLUMN ring TEXT;
ALTER TABLE items ADD COLUMN rang TEXT;
ALTER TABLE routines ADD COLUMN ring INTEGER NOT NULL DEFAULT 0;
