-- Unverified accounts reserve their username and email address until this
-- deadline. Afterwards a new registration may reclaim them. Verification must
-- clear the deadline while holding a lock on the users row. NULL means the
-- account never expires.
ALTER TABLE users ADD COLUMN verification_deadline TIMESTAMPTZ;
