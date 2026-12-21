CREATE TABLE account_restrictions (
    id UUID PRIMARY KEY,
    identity_id UUID NOT NULL REFERENCES identities (id),
    reason TEXT NOT NULL,
    internal_note TEXT,
    created_by UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    expires_at TIMESTAMPTZ,
    ended_at TIMESTAMPTZ,
    ended_by UUID,
    end_note TEXT,
    CONSTRAINT account_restrictions_self_check CHECK (created_by <> identity_id),
    CONSTRAINT account_restrictions_reason_length_check
        CHECK (char_length(reason) BETWEEN 1 AND 1000),
    CONSTRAINT account_restrictions_internal_note_length_check
        CHECK (char_length(internal_note) BETWEEN 1 AND 5000),
    CONSTRAINT account_restrictions_end_note_length_check
        CHECK (char_length(end_note) BETWEEN 1 AND 5000),
    CONSTRAINT account_restrictions_expiry_check CHECK (expires_at > created_at),
    CONSTRAINT account_restrictions_end_order_check CHECK (ended_at >= created_at),
    CONSTRAINT account_restrictions_end_check CHECK (
        CASE
            WHEN ended_at IS NULL THEN ended_by IS NULL AND end_note IS NULL
            WHEN ended_by IS NULL
                THEN end_note IS NULL AND ended_at IS NOT DISTINCT FROM expires_at
            ELSE true
        END
    )
);

CREATE UNIQUE INDEX account_restrictions_unended_key
    ON account_restrictions (identity_id)
    WHERE ended_at IS NULL;

CREATE INDEX account_restrictions_identity_idx ON account_restrictions (identity_id, id DESC);

CREATE FUNCTION protect_account_restriction_history() RETURNS trigger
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
    RAISE EXCEPTION 'account restrictions can only be ended once'
        USING ERRCODE = 'restrict_violation';
END;
$$;

CREATE TRIGGER account_restrictions_protected
    BEFORE UPDATE OR DELETE ON account_restrictions
    FOR EACH ROW EXECUTE FUNCTION protect_account_restriction_history();

CREATE TRIGGER account_restrictions_not_truncated
    BEFORE TRUNCATE ON account_restrictions
    FOR EACH STATEMENT EXECUTE FUNCTION protect_account_restriction_history();
