-- Public presentation of an identity, kept apart from private account data.
CREATE TABLE profiles (
    identity_id UUID PRIMARY KEY
        REFERENCES identities (id) ON DELETE CASCADE,
    display_name TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT profiles_display_name_not_blank_check
        CHECK (btrim(display_name) <> '')
);
