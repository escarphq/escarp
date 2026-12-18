CREATE TABLE email_verification_deliveries (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    recipient_hash BYTEA NOT NULL,
    user_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT email_verification_deliveries_recipient_hash_length_check
        CHECK (octet_length(recipient_hash) = 32)
);

CREATE INDEX email_verification_deliveries_recipient_idx
    ON email_verification_deliveries (recipient_hash, created_at);

CREATE INDEX email_verification_deliveries_user_idx
    ON email_verification_deliveries (user_id, created_at);

CREATE INDEX email_verification_deliveries_created_at_idx
    ON email_verification_deliveries (created_at);

CREATE INDEX users_verification_deadline_idx
    ON users (verification_deadline)
    WHERE verification_deadline IS NOT NULL;

CREATE INDEX email_verification_tokens_expires_at_idx
    ON email_verification_tokens (expires_at);
