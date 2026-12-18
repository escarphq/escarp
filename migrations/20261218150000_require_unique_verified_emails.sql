-- Only verified email addresses must be unique. Unverified registrations may
-- share an address, so registering never reveals whether an address already
-- belongs to an account.
CREATE UNIQUE INDEX user_emails_verified_normalized_address_key
    ON user_emails (normalized_address)
    WHERE verified_at IS NOT NULL;

ALTER TABLE user_emails DROP CONSTRAINT user_emails_normalized_address_key;
