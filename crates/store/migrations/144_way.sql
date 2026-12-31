-- How each person has the program their own way: the screen it opens on, the keys they
-- changed, the short sounds and the arrangement of the home screen. One JSON, empty while
-- nothing was changed, merged inside the transaction that writes it.
ALTER TABLE preferences ADD COLUMN way TEXT NOT NULL DEFAULT '';
