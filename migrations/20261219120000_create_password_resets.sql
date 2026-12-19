CREATE TABLE password_reset_tokens (
    token_hash BYTEA PRIMARY KEY,
    user_email_id UUID NOT NULL REFERENCES user_emails (id) ON DELETE CASCADE,
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT password_reset_tokens_token_hash_length_check
        CHECK (octet_length(token_hash) = 32)
);

CREATE INDEX password_reset_tokens_user_email_id_idx
    ON password_reset_tokens (user_email_id);

CREATE INDEX password_reset_tokens_expires_at_idx
    ON password_reset_tokens (expires_at);

CREATE TABLE password_reset_outbox (
    user_email_id UUID PRIMARY KEY REFERENCES user_emails (id) ON DELETE CASCADE,
    attempts INTEGER NOT NULL DEFAULT 0,
    available_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    requested_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT password_reset_outbox_attempts_check CHECK (attempts >= 0)
);

CREATE INDEX password_reset_outbox_available_at_idx
    ON password_reset_outbox (available_at);

CREATE TABLE password_reset_deliveries (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    recipient_hash BYTEA NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT password_reset_deliveries_recipient_hash_length_check
        CHECK (octet_length(recipient_hash) = 32)
);

CREATE INDEX password_reset_deliveries_recipient_idx
    ON password_reset_deliveries (recipient_hash, created_at);

CREATE INDEX password_reset_deliveries_created_at_idx
    ON password_reset_deliveries (created_at);
