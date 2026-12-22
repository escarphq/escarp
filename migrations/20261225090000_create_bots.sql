CREATE TABLE bots (
    id UUID PRIMARY KEY,
    identity_kind TEXT NOT NULL DEFAULT 'bot',
    owner_id UUID NOT NULL REFERENCES users (id),
    description TEXT NOT NULL,
    source_url TEXT,
    rules_version TEXT NOT NULL,
    rules_accepted_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    paused_at TIMESTAMPTZ,
    disabled_at TIMESTAMPTZ,
    disabled_by UUID,
    disabled_reason TEXT,
    retired_at TIMESTAMPTZ,
    retired_by UUID,
    version BIGINT NOT NULL DEFAULT 1,
    CONSTRAINT bots_identity_kind_check CHECK (identity_kind = 'bot'),
    CONSTRAINT bots_identity_fkey
        FOREIGN KEY (id, identity_kind) REFERENCES identities (id, kind),
    CONSTRAINT bots_description_length_check CHECK (char_length(description) <= 2000),
    CONSTRAINT bots_source_url_check
        CHECK (source_url IS NULL
            OR (source_url LIKE 'https://%' AND char_length(source_url) <= 2000)),
    CONSTRAINT bots_rules_version_check CHECK (rules_version ~ '^[0-9a-z.-]{1,32}$'),
    CONSTRAINT bots_disabled_check
        CHECK ((disabled_at IS NULL) = (disabled_by IS NULL)
            AND (disabled_at IS NULL) = (disabled_reason IS NULL)),
    CONSTRAINT bots_disabled_reason_length_check
        CHECK (char_length(disabled_reason) BETWEEN 1 AND 500),
    CONSTRAINT bots_retired_check CHECK (retired_by IS NULL OR retired_at IS NOT NULL),
    CONSTRAINT bots_version_check CHECK (version > 0)
);

CREATE INDEX bots_owner_id_idx ON bots (owner_id);

CREATE TABLE bot_tokens (
    id UUID PRIMARY KEY,
    bot_id UUID NOT NULL REFERENCES bots (id),
    name TEXT NOT NULL,
    token_hash BYTEA NOT NULL,
    last_four TEXT NOT NULL,
    scopes TEXT[] NOT NULL,
    created_by UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ,
    last_used_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ,
    revoked_by UUID,
    revocation_reason TEXT,
    CONSTRAINT bot_tokens_token_hash_key UNIQUE (token_hash),
    CONSTRAINT bot_tokens_token_hash_length_check CHECK (octet_length(token_hash) = 32),
    CONSTRAINT bot_tokens_last_four_check CHECK (last_four ~ '^[0-9a-f]{4}$'),
    CONSTRAINT bot_tokens_name_length_check CHECK (char_length(name) BETWEEN 1 AND 60),
    CONSTRAINT bot_tokens_scopes_check
        CHECK (scopes <@ ARRAY['articles.create', 'articles.edit']::TEXT[]),
    CONSTRAINT bot_tokens_expiry_check CHECK (expires_at > created_at),
    CONSTRAINT bot_tokens_revocation_check
        CHECK ((revoked_at IS NULL) = (revocation_reason IS NULL)
            AND (revoked_by IS NULL OR revoked_at IS NOT NULL)),
    CONSTRAINT bot_tokens_revocation_reason_check
        CHECK (revocation_reason IN
            ('owner', 'moderation', 'retired', 'password_reset', 'password_change'))
);

CREATE INDEX bot_tokens_bot_id_idx ON bot_tokens (bot_id);

CREATE TABLE bot_capability_requests (
    id UUID PRIMARY KEY,
    bot_id UUID NOT NULL REFERENCES bots (id),
    capability TEXT NOT NULL,
    reason TEXT NOT NULL,
    requested_by UUID NOT NULL,
    requested_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    decided_at TIMESTAMPTZ,
    decided_by UUID,
    decision TEXT,
    decision_note TEXT,
    CONSTRAINT bot_capability_requests_capability_check
        CHECK (capability IN ('articles.create', 'articles.edit')),
    CONSTRAINT bot_capability_requests_reason_length_check
        CHECK (char_length(reason) BETWEEN 1 AND 1000),
    CONSTRAINT bot_capability_requests_decision_check
        CHECK ((decided_at IS NULL) = (decision IS NULL)
            AND (decision IS NULL OR decision IN ('granted', 'declined', 'withdrawn'))),
    CONSTRAINT bot_capability_requests_note_length_check
        CHECK (char_length(decision_note) <= 500)
);

CREATE UNIQUE INDEX bot_capability_requests_open_key
    ON bot_capability_requests (bot_id, capability)
    WHERE decided_at IS NULL;

CREATE INDEX bot_capability_requests_decisions_idx
    ON bot_capability_requests (bot_id, capability, decided_at DESC)
    WHERE decided_at IS NOT NULL;

CREATE TABLE bot_capability_grants (
    id UUID PRIMARY KEY,
    bot_id UUID NOT NULL REFERENCES bots (id),
    capability TEXT NOT NULL,
    granted_by UUID NOT NULL,
    granted_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    note TEXT,
    ended_at TIMESTAMPTZ,
    ended_by UUID,
    end_note TEXT,
    CONSTRAINT bot_capability_grants_capability_check
        CHECK (capability IN ('articles.create', 'articles.edit')),
    CONSTRAINT bot_capability_grants_note_length_check CHECK (char_length(note) <= 500),
    CONSTRAINT bot_capability_grants_end_check
        CHECK (ended_by IS NULL OR ended_at IS NOT NULL),
    CONSTRAINT bot_capability_grants_end_note_length_check
        CHECK (char_length(end_note) <= 500)
);

CREATE UNIQUE INDEX bot_capability_grants_current_key
    ON bot_capability_grants (bot_id, capability)
    WHERE ended_at IS NULL;

CREATE FUNCTION protect_bot_capability_grant_history() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'UPDATE' THEN
        IF OLD.ended_at IS NULL
            AND NEW.ended_at IS NOT NULL
            AND to_jsonb(NEW) - ARRAY['ended_at', 'ended_by', 'end_note']
                = to_jsonb(OLD) - ARRAY['ended_at', 'ended_by', 'end_note']
        THEN
            RETURN NEW;
        END IF;
    END IF;
    RAISE EXCEPTION 'bot capability grants can only be ended once'
        USING ERRCODE = 'restrict_violation';
END;
$$;

CREATE TRIGGER bot_capability_grants_protected
    BEFORE UPDATE OR DELETE ON bot_capability_grants
    FOR EACH ROW EXECUTE FUNCTION protect_bot_capability_grant_history();

CREATE TRIGGER bot_capability_grants_not_truncated
    BEFORE TRUNCATE ON bot_capability_grants
    FOR EACH STATEMENT EXECUTE FUNCTION protect_bot_capability_grant_history();

CREATE FUNCTION protect_bot_identity() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.id IS DISTINCT FROM OLD.id
        OR NEW.identity_kind IS DISTINCT FROM OLD.identity_kind
        OR NEW.owner_id IS DISTINCT FROM OLD.owner_id
        OR (OLD.retired_at IS NOT NULL
            AND (NEW.retired_at IS DISTINCT FROM OLD.retired_at
                OR NEW.retired_by IS DISTINCT FROM OLD.retired_by))
    THEN
        RAISE EXCEPTION 'bot owners and retirements cannot change'
            USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER bots_protected
    BEFORE UPDATE ON bots
    FOR EACH ROW EXECUTE FUNCTION protect_bot_identity();

CREATE FUNCTION protect_bot_token_history() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF to_jsonb(NEW) - ARRAY['last_used_at', 'revoked_at', 'revoked_by', 'revocation_reason']
            IS DISTINCT FROM
            to_jsonb(OLD) - ARRAY['last_used_at', 'revoked_at', 'revoked_by', 'revocation_reason']
        OR (OLD.revoked_at IS NOT NULL
            AND to_jsonb(NEW) - 'last_used_at' IS DISTINCT FROM to_jsonb(OLD) - 'last_used_at')
    THEN
        RAISE EXCEPTION 'bot tokens can only be used and revoked once'
            USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER bot_tokens_protected
    BEFORE UPDATE ON bot_tokens
    FOR EACH ROW EXECUTE FUNCTION protect_bot_token_history();

CREATE FUNCTION reject_role_assignments_of_non_users() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM identities WHERE id = NEW.identity_id AND kind = 'user'
    ) THEN
        RAISE EXCEPTION 'only user accounts can hold roles'
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER role_assignments_users_only
    BEFORE INSERT OR UPDATE ON role_assignments
    FOR EACH ROW EXECUTE FUNCTION reject_role_assignments_of_non_users();
