ALTER TABLE identities
    ADD CONSTRAINT identities_id_kind_key UNIQUE (id, kind);

-- Private account data of a human identity. Deleting an account keeps the
-- identity, so contributions stay attributed and the username stays taken.
CREATE TABLE users (
    id UUID PRIMARY KEY,
    identity_kind TEXT NOT NULL DEFAULT 'user',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT users_identity_kind_check
        CHECK (identity_kind = 'user'),
    CONSTRAINT users_identity_fkey
        FOREIGN KEY (id, identity_kind)
        REFERENCES identities (id, kind) ON DELETE CASCADE
);
