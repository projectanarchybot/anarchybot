-- The accounts of others the apps of a person sign in with: one of each provider before, several
-- now.
CREATE TABLE app_logins (
    person_id TEXT NOT NULL,
    provider TEXT NOT NULL,
    email TEXT NOT NULL,
    nonce BLOB NOT NULL,
    value BLOB NOT NULL,
    PRIMARY KEY (person_id, provider, email)
) STRICT;

INSERT INTO app_logins (person_id, provider, email, nonce, value)
    SELECT person_id, 'google', email, nonce, value FROM google_logins;
DROP TABLE google_logins;

-- An account that signs in with a Microsoft login, and keeps no password.
ALTER TABLE mail_accounts ADD COLUMN microsoft INTEGER NOT NULL DEFAULT 0;

-- A calendar of Google is of the address that signed in, now that a person may have several.
UPDATE calendar_sources SET user = coalesce(
    (SELECT email FROM app_logins WHERE app_logins.person_id = calendar_sources.person_id), user)
    WHERE google = 1;
