-- The queue of what waits, the favourites, the cards under an answer, the messages kept for
-- later and the answers sent on to a group.

-- Where a message that still waits goes in line, when the person moved it. Absent: where it was
-- said.
ALTER TABLE messages ADD COLUMN place INTEGER;
-- The bots a message of a person put in line, as a JSON list. Absent when it asked nobody.
ALTER TABLE messages ADD COLUMN lined TEXT;
-- What came with a message, for the search: 1 an image, 2 another file.
ALTER TABLE messages ADD COLUMN carries INTEGER NOT NULL DEFAULT 0;
-- What a bot put under its answer, as JSON.
ALTER TABLE messages ADD COLUMN card TEXT;
-- Where an answer sent on to a group came from, as JSON.
ALTER TABLE messages ADD COLUMN origin TEXT;

-- The files given before this are found too: each went with the message of a person that
-- followed it, and what a bot made with its answer.
UPDATE messages SET carries = ifnull(
    (SELECT max(a.kind = 'image') + 2 * max(a.kind <> 'image') FROM attachments a
        WHERE a.conversation_id = messages.conversation_id AND a.said_in IS NULL AND NOT a.taken
            AND iif(a.made IS NULL,
                messages.agent_id IS NULL AND a.at <= messages.at AND a.at > ifnull(
                    (SELECT max(p.at) FROM messages p
                        WHERE p.conversation_id = messages.conversation_id
                            AND p.seq < messages.seq), 0),
                json_extract(a.made, '$.message') = messages.id)), 0)
    WHERE conversation_id IN (SELECT conversation_id FROM attachments);

CREATE TRIGGER messages_carrying AFTER INSERT ON messages WHEN new.agent_id IS NULL BEGIN
    UPDATE messages SET carries = ifnull(
        (SELECT max(kind = 'image') + 2 * max(kind <> 'image') FROM attachments
            WHERE conversation_id = new.conversation_id AND said_in IS NULL AND made IS NULL AND NOT taken
                AND at <= new.at AND at > ifnull((SELECT max(at) FROM messages
                    WHERE conversation_id = new.conversation_id AND seq < new.seq), 0)), 0)
        WHERE seq = new.seq;
END;

-- What a bot delivers goes with its answer.
CREATE TRIGGER attachments_delivered AFTER INSERT ON attachments WHEN new.made IS NOT NULL BEGIN
    UPDATE messages SET carries = carries | iif(new.kind = 'image', 1, 2)
        WHERE id = json_extract(new.made, '$.message');
END;

CREATE INDEX messages_that_carry ON messages (seq) WHERE carries <> 0;

-- Each person has their own. It goes with the message.
CREATE TABLE favourites (
    person TEXT NOT NULL,
    message INTEGER NOT NULL REFERENCES messages (seq) ON DELETE CASCADE,
    PRIMARY KEY (person, message)
) STRICT, WITHOUT ROWID;

CREATE INDEX favourites_of_message ON favourites (message);

-- A message kept to be sent at an hour, by the server, once. It leaves when it is sent. What
-- could not be sent stays, with its text, until the person takes it away. Nothing references the
-- conversation, so that the text outlives it.
CREATE TABLE scheduled (
    id TEXT PRIMARY KEY,
    conversation_id TEXT NOT NULL,
    person TEXT NOT NULL,
    text TEXT NOT NULL,
    at INTEGER NOT NULL,
    failed INTEGER NOT NULL DEFAULT 0
) STRICT, WITHOUT ROWID;

CREATE INDEX scheduled_due ON scheduled (at) WHERE NOT failed;
CREATE INDEX scheduled_of ON scheduled (conversation_id, person);
