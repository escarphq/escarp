CREATE TABLE sessions (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    token_hash BYTEA NOT NULL,
    user_agent TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_seen_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL,
    absolute_expires_at TIMESTAMPTZ NOT NULL,
    CONSTRAINT sessions_token_hash_key UNIQUE (token_hash),
    CONSTRAINT sessions_token_hash_length_check
        CHECK (octet_length(token_hash) = 32),
    CONSTRAINT sessions_expiry_check
        CHECK (expires_at <= absolute_expires_at),
    CONSTRAINT sessions_user_agent_length_check
        CHECK (char_length(user_agent) <= 256)
);

CREATE INDEX sessions_user_id_last_seen_at_idx ON sessions (user_id, last_seen_at DESC, id DESC);

CREATE INDEX sessions_expires_at_idx ON sessions (expires_at);
