-- Approving a document, and where each person stopped reading one.

-- A document somebody marked: what is written after the approved version waits in `draft`, and
-- the file keeps the approved one: whoever reads it, downloads it or follows
-- a link to it sees what was approved.
CREATE TABLE file_approvals (
    file_id TEXT PRIMARY KEY,
    -- NULL: that person left, and whoever may change the file approves it.
    approver TEXT,
    -- Versions approved. Marking the document approves the one it has.
    approved INTEGER NOT NULL,
    approved_by TEXT NOT NULL,
    approved_at INTEGER NOT NULL,
    draft TEXT,
    -- What the approver asked to be changed, until it is.
    note TEXT
) STRICT, WITHOUT ROWID;

-- How far down a person was in what they were reading, from 0 to 1.
ALTER TABLE shelf_marks ADD COLUMN place REAL;

CREATE TRIGGER attachments_unapproved AFTER DELETE ON attachments BEGIN
    DELETE FROM file_approvals WHERE file_id = old.id;
END;

CREATE TRIGGER documents_unapproved AFTER DELETE ON documents BEGIN
    DELETE FROM file_approvals WHERE file_id = old.item_id;
END;
