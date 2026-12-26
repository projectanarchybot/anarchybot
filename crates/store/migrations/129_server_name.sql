-- What the person calls the server. NULL is the name of the computer itself.
ALTER TABLE settings ADD COLUMN server_name TEXT;

-- The preparing is two questions now: the account (0 before anyone looked, 1 while it is asked) and
-- the first bot (2). Every step after the account had one, and so goes to the bot.
UPDATE settings SET preparing = min(preparing, 2);
