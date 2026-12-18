-- Email addresses are private and must never be joined into public data.
CREATE TABLE user_emails (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    address TEXT NOT NULL,
    normalized_address TEXT NOT NULL,
    is_primary BOOLEAN NOT NULL DEFAULT false,
    verified_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT user_emails_normalized_address_key UNIQUE (normalized_address)
);

CREATE INDEX user_emails_user_id_idx ON user_emails (user_id);

CREATE UNIQUE INDEX user_emails_one_primary_per_user_idx
    ON user_emails (user_id)
    WHERE is_primary;
