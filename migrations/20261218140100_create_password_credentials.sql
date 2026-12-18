-- Password credentials are private and kept apart from identities and profiles.
CREATE TABLE password_credentials (
    user_id UUID PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    password_hash TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT password_credentials_password_hash_argon2id_check
        CHECK (password_hash LIKE '$argon2id$%')
);
