CREATE TABLE article_protections (
    id UUID PRIMARY KEY,
    article_id UUID NOT NULL REFERENCES articles (id),
    reason TEXT NOT NULL,
    internal_note TEXT,
    created_by UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    expires_at TIMESTAMPTZ,
    ended_at TIMESTAMPTZ,
    ended_by UUID,
    end_kind TEXT,
    CONSTRAINT article_protections_reason_length_check
        CHECK (char_length(reason) BETWEEN 1 AND 1000),
    CONSTRAINT article_protections_internal_note_length_check
        CHECK (char_length(internal_note) BETWEEN 1 AND 5000),
    CONSTRAINT article_protections_expiry_check CHECK (expires_at > created_at),
    CONSTRAINT article_protections_end_kind_check CHECK (end_kind IN ('lifted', 'replaced')),
    CONSTRAINT article_protections_end_order_check CHECK (ended_at >= created_at),
    CONSTRAINT article_protections_end_check CHECK (
        (ended_by IS NULL) = (end_kind IS NULL)
        AND CASE
            WHEN ended_at IS NULL THEN ended_by IS NULL
            WHEN ended_by IS NULL THEN ended_at IS NOT DISTINCT FROM expires_at
            ELSE true
        END
    )
);

CREATE UNIQUE INDEX article_protections_unended_key
    ON article_protections (article_id)
    WHERE ended_at IS NULL;

CREATE INDEX article_protections_article_idx ON article_protections (article_id, id DESC);

CREATE FUNCTION protect_article_protection_history() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'UPDATE' THEN
        IF OLD.ended_at IS NULL
            AND NEW.ended_at IS NOT NULL
            AND to_jsonb(NEW) - ARRAY['ended_at', 'ended_by', 'end_kind']
                = to_jsonb(OLD) - ARRAY['ended_at', 'ended_by', 'end_kind']
        THEN
            RETURN NEW;
        END IF;
    END IF;
    RAISE EXCEPTION 'article protections can only be ended once'
        USING ERRCODE = 'restrict_violation';
END;
$$;

CREATE TRIGGER article_protections_protected
    BEFORE UPDATE OR DELETE ON article_protections
    FOR EACH ROW EXECUTE FUNCTION protect_article_protection_history();

CREATE TRIGGER article_protections_not_truncated
    BEFORE TRUNCATE ON article_protections
    FOR EACH STATEMENT EXECUTE FUNCTION protect_article_protection_history();
