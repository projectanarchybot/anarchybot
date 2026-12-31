-- How each person has the voice: how long it waits until they finish, how fast it speaks and
-- whether it reads the answers by itself.
ALTER TABLE preferences ADD COLUMN voice_wait TEXT NOT NULL DEFAULT 'normal';
ALTER TABLE preferences ADD COLUMN voice_speed INTEGER NOT NULL DEFAULT 100;
ALTER TABLE preferences ADD COLUMN voice_reads INTEGER NOT NULL DEFAULT 0;
