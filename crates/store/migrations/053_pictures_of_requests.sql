-- The page a last button is on, kept while the person is asked about it and no longer.
ALTER TABLE approvals ADD COLUMN picture TEXT;

CREATE TRIGGER approval_picture_answered AFTER UPDATE OF answer ON approvals
WHEN new.answer IS NOT NULL AND new.picture IS NOT NULL
BEGIN
    UPDATE approvals SET picture = NULL WHERE id = new.id;
END;
