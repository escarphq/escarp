CREATE TABLE instance_settings (
    singleton BOOLEAN PRIMARY KEY DEFAULT true,
    access TEXT NOT NULL,
    registration TEXT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_by UUID,
    CONSTRAINT instance_settings_singleton_check CHECK (singleton),
    CONSTRAINT instance_settings_access_check CHECK (access IN ('private', 'public')),
    CONSTRAINT instance_settings_registration_check
        CHECK (registration IN ('closed', 'invitation_only', 'open'))
);

INSERT INTO instance_settings (access, registration) VALUES ('public', 'open');

CREATE TABLE instance_invitations (
    id UUID PRIMARY KEY,
    code_hash BYTEA NOT NULL,
    kind TEXT NOT NULL,
    email_address TEXT,
    normalized_email_address TEXT,
    note TEXT,
    created_by UUID,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ,
    redeemed_at TIMESTAMPTZ,
    redeemed_by UUID REFERENCES identities (id) ON DELETE SET NULL,
    revoked_at TIMESTAMPTZ,
    revoked_by UUID,
    personal_data_erased_at TIMESTAMPTZ,
    CONSTRAINT instance_invitations_code_hash_key UNIQUE (code_hash),
    CONSTRAINT instance_invitations_code_hash_length_check CHECK (octet_length(code_hash) = 32),
    CONSTRAINT instance_invitations_kind_check CHECK (kind IN ('personal', 'transferable')),
    CONSTRAINT instance_invitations_email_pair_check
        CHECK ((email_address IS NULL) = (normalized_email_address IS NULL)),
    CONSTRAINT instance_invitations_email_kind_check CHECK (
        CASE kind
            WHEN 'personal'
                THEN email_address IS NOT NULL OR personal_data_erased_at IS NOT NULL
            ELSE email_address IS NULL
        END
    ),
    CONSTRAINT instance_invitations_note_length_check CHECK (char_length(note) BETWEEN 1 AND 500),
    CONSTRAINT instance_invitations_expiry_check CHECK (expires_at > created_at),
    CONSTRAINT instance_invitations_redemption_check
        CHECK (redeemed_by IS NULL OR redeemed_at IS NOT NULL),
    CONSTRAINT instance_invitations_revocation_check
        CHECK (revoked_by IS NULL OR revoked_at IS NOT NULL),
    CONSTRAINT instance_invitations_end_check
        CHECK (redeemed_at IS NULL OR revoked_at IS NULL),
    CONSTRAINT instance_invitations_erasure_check CHECK (
        personal_data_erased_at IS NULL
        OR (email_address IS NULL
            AND note IS NULL
            AND (redeemed_at IS NOT NULL OR revoked_at IS NOT NULL OR expires_at IS NOT NULL))
    )
);

CREATE UNIQUE INDEX instance_invitations_redeemed_by_key
    ON instance_invitations (redeemed_by)
    WHERE redeemed_by IS NOT NULL;

CREATE INDEX instance_invitations_personal_data_idx
    ON instance_invitations (id)
    WHERE email_address IS NOT NULL OR note IS NOT NULL;

CREATE TABLE instance_admissions (
    identity_id UUID PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    source TEXT NOT NULL,
    invitation_id UUID REFERENCES instance_invitations (id),
    granted_by UUID,
    granted_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT instance_admissions_invitation_key UNIQUE (invitation_id),
    CONSTRAINT instance_admissions_source_check CHECK (
        CASE source
            WHEN 'invitation' THEN invitation_id IS NOT NULL AND granted_by IS NULL
            WHEN 'administrator' THEN invitation_id IS NULL AND granted_by IS NOT NULL
            WHEN 'command_line' THEN invitation_id IS NULL AND granted_by IS NULL
            ELSE false
        END
    )
);

CREATE INDEX instance_admissions_granted_idx
    ON instance_admissions (granted_at DESC, identity_id DESC);
