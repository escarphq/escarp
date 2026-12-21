CREATE TABLE redactions (
    id UUID PRIMARY KEY,
    actor_id UUID,
    category TEXT NOT NULL,
    case_reference TEXT NOT NULL,
    subject_type TEXT NOT NULL,
    subject_id UUID NOT NULL,
    targets JSONB NOT NULL,
    affected JSONB NOT NULL,
    replay_of UUID,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT redactions_category_check
        CHECK (category IN ('copyright', 'privacy', 'personality_rights', 'illegal', 'other')),
    CONSTRAINT redactions_case_reference_check
        CHECK (case_reference ~ '^[A-Za-z0-9._-]{1,100}$'),
    CONSTRAINT redactions_subject_type_check
        CHECK (subject_type IN ('article', 'profile')),
    CONSTRAINT redactions_replay_check CHECK (replay_of IS NULL OR replay_of <> id),
    CONSTRAINT redactions_actor_check CHECK (actor_id IS NOT NULL OR replay_of IS NOT NULL)
);

CREATE INDEX redactions_subject_idx ON redactions (subject_type, subject_id);
CREATE INDEX redactions_replay_of_idx ON redactions (replay_of) WHERE replay_of IS NOT NULL;
CREATE INDEX redactions_case_reference_idx ON redactions (case_reference);

CREATE TABLE redaction_revisions (
    redaction_id UUID NOT NULL REFERENCES redactions (id),
    revision_id UUID NOT NULL REFERENCES article_revisions (id),
    treatment TEXT NOT NULL,
    head_mapping JSONB,
    PRIMARY KEY (redaction_id, revision_id),
    CONSTRAINT redaction_revisions_treatment_check
        CHECK (treatment IN ('redacted', 'remapped', 'unchanged'))
);

CREATE INDEX redaction_revisions_revision_idx ON redaction_revisions (revision_id);

CREATE TABLE redacted_elements (
    subject_id UUID NOT NULL,
    element_id UUID NOT NULL,
    redaction_id UUID NOT NULL REFERENCES redactions (id),
    PRIMARY KEY (subject_id, element_id, redaction_id)
);

CREATE INDEX redacted_elements_redaction_idx ON redacted_elements (redaction_id);

CREATE TABLE redaction_markers (
    subject_id UUID NOT NULL,
    element_id UUID NOT NULL,
    redaction_id UUID NOT NULL REFERENCES redactions (id),
    PRIMARY KEY (subject_id, element_id, redaction_id)
);

CREATE INDEX redaction_markers_redaction_idx ON redaction_markers (redaction_id);

CREATE TABLE redaction_register_outbox (
    entry_id UUID NOT NULL,
    kind TEXT NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    available_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    written_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (kind, entry_id),
    CONSTRAINT redaction_register_outbox_kind_check
        CHECK (kind IN ('redaction', 'media_removal'))
);

CREATE INDEX redaction_register_outbox_pending_idx
    ON redaction_register_outbox (available_at)
    WHERE written_at IS NULL;

CREATE TABLE redaction_register_identity (
    singleton BOOLEAN PRIMARY KEY DEFAULT true,
    register_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT redaction_register_identity_singleton_check CHECK (singleton)
);

CREATE FUNCTION reject_redaction_record_change() RETURNS trigger
    LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'redaction records are immutable'
        USING ERRCODE = 'restrict_violation';
END;
$$;

CREATE TRIGGER redactions_immutable
    BEFORE UPDATE OR DELETE ON redactions
    FOR EACH ROW EXECUTE FUNCTION reject_redaction_record_change();

CREATE TRIGGER redactions_no_truncate
    BEFORE TRUNCATE ON redactions
    FOR EACH STATEMENT EXECUTE FUNCTION reject_redaction_record_change();

CREATE TRIGGER redaction_revisions_immutable
    BEFORE UPDATE OR DELETE ON redaction_revisions
    FOR EACH ROW EXECUTE FUNCTION reject_redaction_record_change();

CREATE TRIGGER redaction_revisions_no_truncate
    BEFORE TRUNCATE ON redaction_revisions
    FOR EACH STATEMENT EXECUTE FUNCTION reject_redaction_record_change();

CREATE TRIGGER redacted_elements_immutable
    BEFORE UPDATE OR DELETE ON redacted_elements
    FOR EACH ROW EXECUTE FUNCTION reject_redaction_record_change();

CREATE TRIGGER redacted_elements_no_truncate
    BEFORE TRUNCATE ON redacted_elements
    FOR EACH STATEMENT EXECUTE FUNCTION reject_redaction_record_change();

CREATE TRIGGER redaction_markers_immutable
    BEFORE UPDATE OR DELETE ON redaction_markers
    FOR EACH ROW EXECUTE FUNCTION reject_redaction_record_change();

CREATE TRIGGER redaction_markers_no_truncate
    BEFORE TRUNCATE ON redaction_markers
    FOR EACH STATEMENT EXECUTE FUNCTION reject_redaction_record_change();

CREATE TRIGGER redaction_register_identity_immutable
    BEFORE UPDATE OR DELETE ON redaction_register_identity
    FOR EACH ROW EXECUTE FUNCTION reject_redaction_record_change();

CREATE TRIGGER redaction_register_identity_no_truncate
    BEFORE TRUNCATE ON redaction_register_identity
    FOR EACH STATEMENT EXECUTE FUNCTION reject_redaction_record_change();

ALTER TABLE document_drafts
    ADD COLUMN redacted_at TIMESTAMPTZ,
    ADD COLUMN redacted_version BIGINT,
    ADD CONSTRAINT document_drafts_redaction_check
        CHECK ((redacted_at IS NULL) = (redacted_version IS NULL));

ALTER TABLE media
    DROP CONSTRAINT media_uploaded_check,
    ADD CONSTRAINT media_uploaded_check
        CHECK (
            status IN ('uploading', 'removed')
            OR (content_type IS NOT NULL AND sha256 IS NOT NULL)
        );

ALTER TABLE article_revisions
    ADD COLUMN redacted_at TIMESTAMPTZ,
    ADD COLUMN summary_redacted BOOLEAN NOT NULL DEFAULT false,
    ADD CONSTRAINT article_revisions_summary_redacted_check
        CHECK (NOT summary_redacted OR summary = '');

CREATE FUNCTION bound_redaction(subject UUID, subject_kind TEXT) RETURNS redactions
    LANGUAGE plpgsql
AS $$
DECLARE
    setting TEXT := nullif(current_setting('rhemon.redaction_id', true), '');
    bound redactions;
BEGIN
    IF setting IS NULL THEN
        RAISE EXCEPTION 'this change requires a redaction of the current transaction'
            USING ERRCODE = 'restrict_violation';
    END IF;
    SELECT * INTO bound
    FROM redactions
    WHERE id = setting::uuid
        AND xmin = pg_current_xact_id()::xid
        AND subject_type = subject_kind
        AND subject_id = subject;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'this change is not bound to a redaction of its subject'
            USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN bound;
END;
$$;

CREATE FUNCTION redaction_remap_is_exact(old_document JSONB, new_document JSONB, mapping JSONB)
    RETURNS boolean
    LANGUAGE plpgsql
AS $$
DECLARE
    uuid_pattern CONSTANT TEXT :=
        '[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}';
    reverse_mapping JSONB;
    old_text TEXT := old_document::text;
    new_text TEXT := new_document::text;
    restored TEXT;
BEGIN
    SELECT COALESCE(jsonb_object_agg(value, key), '{}'::jsonb)
    INTO reverse_mapping
    FROM jsonb_each_text(mapping);
    IF EXISTS (
        SELECT 1
        FROM regexp_matches(old_text, uuid_pattern, 'g') AS found (match)
        WHERE reverse_mapping ? found.match[1]
    ) THEN
        RETURN false;
    END IF;
    SELECT string_agg(
        pieces.piece || COALESCE(replacements.quoted, ''), '' ORDER BY pieces.position
    )
    INTO restored
    FROM regexp_split_to_table(new_text, '"' || uuid_pattern || '"')
            WITH ORDINALITY AS pieces (piece, position)
    LEFT JOIN (
        SELECT found.position,
               '"' || COALESCE(reverse_mapping ->> found.match[1], found.match[1]) || '"'
                   AS quoted
        FROM regexp_matches(new_text, '"(' || uuid_pattern || ')"', 'g')
                WITH ORDINALITY AS found (match, position)
    ) AS replacements ON replacements.position = pieces.position;
    RETURN restored::jsonb IS NOT DISTINCT FROM old_document;
END;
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
            AND NOT (
                bound.targets -> 'elements' IS NOT DISTINCT FROM '"all"'::jsonb
                OR (jsonb_typeof(bound.targets -> 'summaries') = 'array'
                    AND (bound.targets -> 'summaries') ? OLD.id::text)
            ) THEN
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

ALTER TABLE articles
    ADD COLUMN title_redacted BOOLEAN NOT NULL DEFAULT false,
    DROP CONSTRAINT articles_title_length_check,
    ADD CONSTRAINT articles_title_length_check
        CHECK (
            (title_redacted AND title = '')
            OR (NOT title_redacted AND char_length(title) BETWEEN 1 AND 300)
        );

ALTER TABLE article_addresses
    ADD COLUMN id UUID NOT NULL DEFAULT gen_random_uuid(),
    ADD COLUMN redacted_at TIMESTAMPTZ,
    ADD CONSTRAINT article_addresses_id_key UNIQUE (id);

ALTER TABLE article_address_changes
    ALTER COLUMN actor_id DROP NOT NULL,
    ADD CONSTRAINT article_address_changes_actor_check
        CHECK (actor_id IS NOT NULL OR reason = 'Removed for legal reasons'),
    ADD COLUMN reason_redacted BOOLEAN NOT NULL DEFAULT false,
    DROP CONSTRAINT article_address_changes_reason_check,
    ADD CONSTRAINT article_address_changes_reason_check
        CHECK ((reason IS NULL) = (slug = previous_slug) OR reason_redacted),
    ADD CONSTRAINT article_address_changes_reason_redacted_check
        CHECK (NOT reason_redacted OR (reason IS NULL AND slug <> previous_slug));

CREATE FUNCTION restrict_article_address_change() RETURNS trigger
    LANGUAGE plpgsql
AS $$
DECLARE
    bound redactions;
BEGIN
    IF TG_OP <> 'UPDATE' THEN
        RAISE EXCEPTION 'the addresses of articles are immutable'
            USING ERRCODE = 'restrict_violation';
    END IF;
    bound := bound_redaction(OLD.article_id, 'article');
    IF OLD.redacted_at IS NOT NULL
        OR NEW.redacted_at IS DISTINCT FROM bound.created_at
        OR (NEW.id, NEW.language, NEW.slug, NEW.article_id, NEW.created_at)
            IS DISTINCT FROM
           (OLD.id, OLD.language, OLD.slug, OLD.article_id, OLD.created_at) THEN
        RAISE EXCEPTION 'an address can only be marked as redacted once'
            USING ERRCODE = 'restrict_violation';
    END IF;
    IF jsonb_typeof(bound.affected -> 'addresses') IS DISTINCT FROM 'array'
        OR NOT (bound.affected -> 'addresses') ? OLD.id::text THEN
        RAISE EXCEPTION 'the address is not part of the redaction'
            USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN NEW;
END;
$$;

CREATE FUNCTION restrict_article_address_history_change() RETURNS trigger
    LANGUAGE plpgsql
AS $$
DECLARE
    bound redactions;
BEGIN
    IF TG_OP <> 'UPDATE' THEN
        RAISE EXCEPTION 'the address history of articles is immutable'
            USING ERRCODE = 'restrict_violation';
    END IF;
    bound := bound_redaction(OLD.article_id, 'article');
    IF OLD.reason_redacted
        OR OLD.reason IS NULL
        OR NEW.reason IS NOT NULL
        OR NOT NEW.reason_redacted
        OR (NEW.id, NEW.article_id, NEW.previous_language, NEW.previous_slug, NEW.language,
            NEW.slug, NEW.claims_address, NEW.actor_id, NEW.created_at)
            IS DISTINCT FROM
           (OLD.id, OLD.article_id, OLD.previous_language, OLD.previous_slug, OLD.language,
            OLD.slug, OLD.claims_address, OLD.actor_id, OLD.created_at) THEN
        RAISE EXCEPTION 'an address change can only lose its reason once'
            USING ERRCODE = 'restrict_violation';
    END IF;
    IF jsonb_typeof(bound.affected -> 'address_change_reasons') IS DISTINCT FROM 'array'
        OR NOT (bound.affected -> 'address_change_reasons') ? OLD.id::text THEN
        RAISE EXCEPTION 'the address change is not part of the redaction'
            USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN NEW;
END;
$$;

DROP TRIGGER article_addresses_immutable ON article_addresses;
DROP TRIGGER article_address_changes_immutable ON article_address_changes;

CREATE TRIGGER article_addresses_immutable
    BEFORE UPDATE OR DELETE ON article_addresses
    FOR EACH ROW EXECUTE FUNCTION restrict_article_address_change();

CREATE TRIGGER article_address_changes_immutable
    BEFORE UPDATE OR DELETE ON article_address_changes
    FOR EACH ROW EXECUTE FUNCTION restrict_article_address_history_change();
