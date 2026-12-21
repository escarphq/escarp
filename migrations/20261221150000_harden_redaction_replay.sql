CREATE FUNCTION redaction_covers_summary(bound redactions, revision UUID) RETURNS boolean
    LANGUAGE sql
    IMMUTABLE
AS $$
    SELECT COALESCE(bound.targets -> 'elements' = '"all"'::jsonb, false)
        OR COALESCE(
            jsonb_typeof(bound.targets -> 'summaries') = 'array'
                AND (bound.targets -> 'summaries') ? revision::text,
            false)
        OR COALESCE(
            bound.replay_of IS NOT NULL
                AND jsonb_typeof(bound.affected -> 'summaries') = 'array'
                AND (bound.affected -> 'summaries') ? revision::text,
            false)
$$;

CREATE OR REPLACE FUNCTION reject_article_revision_change() RETURNS trigger
    LANGUAGE plpgsql
AS $$
DECLARE
    bound redactions;
    bound_treatment TEXT;
    mapping JSONB;
    current_head UUID;
BEGIN
    IF TG_OP <> 'UPDATE' THEN
        RAISE EXCEPTION 'article revisions are immutable'
            USING ERRCODE = 'restrict_violation';
    END IF;
    bound := bound_redaction(OLD.article_id, 'article');
    SELECT treatment, head_mapping INTO bound_treatment, mapping
    FROM redaction_revisions
    WHERE redaction_id = bound.id AND revision_id = OLD.id;
    IF NOT FOUND OR bound_treatment NOT IN ('redacted', 'remapped', 'unchanged') THEN
        RAISE EXCEPTION 'this revision is not part of the redaction'
            USING ERRCODE = 'restrict_violation';
    END IF;
    IF to_jsonb(NEW) - '{document,document_bytes,summary,summary_redacted,redacted_at}'::text[]
        IS DISTINCT FROM
       to_jsonb(OLD) - '{document,document_bytes,summary,summary_redacted,redacted_at}'::text[] THEN
        RAISE EXCEPTION 'redactions never change the identity of a revision'
            USING ERRCODE = 'restrict_violation';
    END IF;
    IF OLD.summary_redacted AND NOT NEW.summary_redacted THEN
        RAISE EXCEPTION 'a redacted summary stays redacted'
            USING ERRCODE = 'restrict_violation';
    END IF;
    IF OLD.redacted_at IS NOT NULL
        AND (NEW.redacted_at IS NULL OR NEW.redacted_at < OLD.redacted_at) THEN
        RAISE EXCEPTION 'the redaction time never moves backwards'
            USING ERRCODE = 'restrict_violation';
    END IF;
    IF bound_treatment = 'remapped' THEN
        IF NEW.redacted_at IS DISTINCT FROM OLD.redacted_at
            OR NEW.summary IS DISTINCT FROM OLD.summary
            OR NEW.summary_redacted IS DISTINCT FROM OLD.summary_redacted THEN
            RAISE EXCEPTION 'a remap changes only the document'
                USING ERRCODE = 'restrict_violation';
        END IF;
        SELECT head_revision_id INTO current_head FROM articles WHERE id = OLD.article_id;
        IF current_head IS DISTINCT FROM OLD.id THEN
            RAISE EXCEPTION 'only the current head can be remapped'
                USING ERRCODE = 'restrict_violation';
        END IF;
        IF mapping IS NULL OR NOT redaction_remap_is_exact(OLD.document, NEW.document, mapping) THEN
            RAISE EXCEPTION 'the document is not a remap of the stored document'
                USING ERRCODE = 'restrict_violation';
        END IF;
    ELSE
        IF mapping IS NOT NULL THEN
            SELECT head_revision_id INTO current_head FROM articles WHERE id = OLD.article_id;
            IF current_head IS DISTINCT FROM OLD.id THEN
                RAISE EXCEPTION 'only the current head can be remapped'
                    USING ERRCODE = 'restrict_violation';
            END IF;
            IF NOT redaction_remap_is_exact(OLD.document, NEW.document, mapping) THEN
                RAISE EXCEPTION 'the document is not a remap of the stored document'
                    USING ERRCODE = 'restrict_violation';
            END IF;
        END IF;
        IF (NEW.summary IS DISTINCT FROM OLD.summary
                OR NEW.summary_redacted IS DISTINCT FROM OLD.summary_redacted)
            AND NOT redaction_covers_summary(bound, OLD.id) THEN
            RAISE EXCEPTION 'the summary of this revision is not part of the redaction'
                USING ERRCODE = 'restrict_violation';
        END IF;
        IF bound_treatment = 'unchanged'
            AND (NEW.document IS DISTINCT FROM OLD.document OR NOT NEW.summary_redacted) THEN
            RAISE EXCEPTION 'an unchanged revision only loses its summary'
                USING ERRCODE = 'restrict_violation';
        END IF;
        IF NEW.redacted_at IS DISTINCT FROM bound.created_at THEN
            RAISE EXCEPTION 'a redacted revision carries the time of its redaction'
                USING ERRCODE = 'restrict_violation';
        END IF;
        IF NEW.summary IS DISTINCT FROM OLD.summary
            AND NOT (NEW.summary = '' AND NEW.summary_redacted) THEN
            RAISE EXCEPTION 'a redaction only clears the summary'
                USING ERRCODE = 'restrict_violation';
        END IF;
    END IF;
    RETURN NEW;
END;
$$;

ALTER TABLE article_address_changes
    DROP CONSTRAINT article_address_changes_determined_check,
    ADD CONSTRAINT article_address_changes_determined_check
        CHECK (
            language <> 'und'
            OR (reason IS NOT DISTINCT FROM 'Removed for legal reasons' AND NOT reason_redacted)
        ),
    DROP CONSTRAINT article_address_changes_actor_check,
    ADD CONSTRAINT article_address_changes_actor_check
        CHECK (
            actor_id IS NOT NULL
            OR reason IS NOT DISTINCT FROM 'Removed for legal reasons'
            OR reason_redacted
        );

CREATE TABLE redaction_outstanding (
    entry_id UUID NOT NULL,
    kind TEXT NOT NULL,
    code TEXT NOT NULL,
    found_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (kind, entry_id, code),
    CONSTRAINT redaction_outstanding_kind_check
        CHECK (kind IN ('redaction', 'media_removal', 'replay'))
);

ALTER TABLE profile_documents
    ADD COLUMN visibility_changed_at TIMESTAMPTZ NOT NULL DEFAULT now();
