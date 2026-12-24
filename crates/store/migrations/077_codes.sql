-- The second step of a sign-in: the key of an authenticator app, sealed as the password is, and
-- whether the code that comes by e-mail is read.
ALTER TABLE site_passwords ADD COLUMN code_nonce BLOB;
ALTER TABLE site_passwords ADD COLUMN code_value BLOB;
ALTER TABLE site_passwords ADD COLUMN code_by_mail INTEGER NOT NULL DEFAULT 0;
-- The latest step of the clock whose code was written: none is written twice.
ALTER TABLE site_passwords ADD COLUMN code_step INTEGER;
-- The site refused the password: it is not tried again until the person saves it anew.
ALTER TABLE site_passwords ADD COLUMN refused INTEGER NOT NULL DEFAULT 0;
-- The request by which the person was last called to sign in: while it waits, no other is made.
ALTER TABLE site_passwords ADD COLUMN called TEXT;
