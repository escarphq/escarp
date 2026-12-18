-- Identities are the stable, public actors that content is attributed to.
-- They outlive the private accounts attached to them.
CREATE TABLE identities (
    id UUID PRIMARY KEY,
    kind TEXT NOT NULL,
    username TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT identities_kind_check
        CHECK (kind IN ('user', 'bot', 'organization', 'system')),
    CONSTRAINT identities_username_lowercase_check
        CHECK (username = lower(username)),
    CONSTRAINT identities_username_key UNIQUE (username)
);
