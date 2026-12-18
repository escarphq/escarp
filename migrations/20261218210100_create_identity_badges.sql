CREATE TABLE identity_badges (
    id UUID PRIMARY KEY,
    identity_id UUID NOT NULL REFERENCES identities (id) ON DELETE CASCADE,
    badge TEXT NOT NULL,
    origin TEXT NOT NULL,
    awarded_by UUID,
    note TEXT,
    awarded_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ,
    ended_at TIMESTAMPTZ,
    end_reason TEXT,
    ended_by UUID,
    end_note TEXT,
    featured BOOLEAN NOT NULL DEFAULT false,
    CONSTRAINT identity_badges_badge_format_check CHECK (badge ~ '^[a-z][a-z_]*$'),
    CONSTRAINT identity_badges_origin_check CHECK (origin IN ('administrator', 'system')),
    CONSTRAINT identity_badges_administrator_check
        CHECK (origin <> 'administrator' OR awarded_by IS NOT NULL),
    CONSTRAINT identity_badges_expiry_check CHECK (expires_at > awarded_at),
    CONSTRAINT identity_badges_end_check CHECK ((ended_at IS NULL) = (end_reason IS NULL)),
    CONSTRAINT identity_badges_end_reason_check CHECK (end_reason IN ('revoked', 'superseded')),
    CONSTRAINT identity_badges_revocation_check
        CHECK (end_reason IS DISTINCT FROM 'revoked' OR (end_note IS NOT NULL AND ended_by IS NOT NULL)),
    CONSTRAINT identity_badges_note_length_check CHECK (char_length(note) <= 500),
    CONSTRAINT identity_badges_end_note_length_check CHECK (char_length(end_note) <= 500),
    CONSTRAINT identity_badges_featured_check CHECK (NOT featured OR ended_at IS NULL)
);

CREATE UNIQUE INDEX identity_badges_current_key
    ON identity_badges (identity_id, badge)
    WHERE ended_at IS NULL;
