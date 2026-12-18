CREATE TABLE document_drafts (
    id UUID PRIMARY KEY,
    owner_id UUID NOT NULL REFERENCES identities (id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    version BIGINT NOT NULL DEFAULT 1,
    schema_version INTEGER NOT NULL,
    document JSONB NOT NULL,
    document_bytes INTEGER NOT NULL,
    title TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT document_drafts_binding_key UNIQUE (id, kind, owner_id),
    CONSTRAINT document_drafts_kind_check CHECK (kind IN ('article')),
    CONSTRAINT document_drafts_version_check CHECK (version > 0),
    CONSTRAINT document_drafts_schema_version_check CHECK (schema_version > 0),
    CONSTRAINT document_drafts_document_bytes_check CHECK (document_bytes > 0),
    CONSTRAINT document_drafts_title_length_check CHECK (char_length(title) <= 300)
);

ALTER TABLE document_drafts ALTER COLUMN document SET COMPRESSION lz4;

CREATE INDEX document_drafts_owner_recent_idx
    ON document_drafts (owner_id, updated_at DESC, id DESC);

CREATE TABLE article_drafts (
    draft_id UUID PRIMARY KEY,
    kind TEXT NOT NULL,
    owner_id UUID NOT NULL,
    article_id UUID,
    base_revision_id UUID,
    proposed_slug TEXT,
    CONSTRAINT article_drafts_draft_fkey
        FOREIGN KEY (draft_id, kind, owner_id)
        REFERENCES document_drafts (id, kind, owner_id)
        ON DELETE CASCADE,
    CONSTRAINT article_drafts_base_revision_fkey
        FOREIGN KEY (article_id, base_revision_id)
        REFERENCES article_revisions (article_id, id),
    CONSTRAINT article_drafts_kind_check CHECK (kind = 'article'),
    CONSTRAINT article_drafts_target_check
        CHECK (
            (article_id IS NULL AND base_revision_id IS NULL)
            OR (article_id IS NOT NULL AND base_revision_id IS NOT NULL AND proposed_slug IS NULL)
        ),
    CONSTRAINT article_drafts_proposed_slug_check
        CHECK (
            proposed_slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$'
            AND char_length(proposed_slug) <= 100
            AND proposed_slug !~ '^[0-9a-f]{32}$'
            AND proposed_slug !~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$'
            AND proposed_slug <> 'random'
        )
);

CREATE UNIQUE INDEX article_drafts_owner_article_key
    ON article_drafts (owner_id, article_id)
    WHERE article_id IS NOT NULL;

CREATE FUNCTION reject_article_draft_rebinding() RETURNS trigger
    LANGUAGE plpgsql
AS $$
BEGIN
    IF NEW.draft_id IS DISTINCT FROM OLD.draft_id
        OR NEW.kind IS DISTINCT FROM OLD.kind
        OR NEW.owner_id IS DISTINCT FROM OLD.owner_id
        OR NEW.article_id IS DISTINCT FROM OLD.article_id THEN
        RAISE EXCEPTION 'the article of a draft cannot change'
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER article_drafts_binding_immutable
    BEFORE UPDATE ON article_drafts
    FOR EACH ROW EXECUTE FUNCTION reject_article_draft_rebinding();

CREATE FUNCTION check_document_draft_binding() RETURNS trigger
    LANGUAGE plpgsql
AS $$
DECLARE
    draft UUID;
BEGIN
    IF TG_TABLE_NAME = 'document_drafts' THEN
        draft := NEW.id;
    ELSE
        draft := OLD.draft_id;
    END IF;
    IF EXISTS (SELECT 1 FROM document_drafts WHERE id = draft)
        AND NOT EXISTS (SELECT 1 FROM article_drafts WHERE draft_id = draft) THEN
        RAISE EXCEPTION 'every draft needs a binding of its kind'
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    RETURN NULL;
END;
$$;

CREATE CONSTRAINT TRIGGER document_drafts_binding_check
    AFTER INSERT ON document_drafts
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION check_document_draft_binding();

CREATE CONSTRAINT TRIGGER article_drafts_binding_check
    AFTER DELETE ON article_drafts
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION check_document_draft_binding();

CREATE TABLE document_draft_media (
    draft_id UUID NOT NULL REFERENCES document_drafts (id) ON DELETE CASCADE,
    media_id UUID NOT NULL REFERENCES media (id),
    PRIMARY KEY (draft_id, media_id)
);

CREATE INDEX document_draft_media_media_id_idx ON document_draft_media (media_id);

CREATE TABLE article_draft_publications (
    draft_id UUID PRIMARY KEY,
    owner_id UUID NOT NULL REFERENCES identities (id) ON DELETE CASCADE,
    draft_version BIGINT NOT NULL,
    article_id UUID NOT NULL,
    revision_id UUID NOT NULL,
    published_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT article_draft_publications_revision_fkey
        FOREIGN KEY (article_id, revision_id)
        REFERENCES article_revisions (article_id, id),
    CONSTRAINT article_draft_publications_version_check CHECK (draft_version > 0)
);

CREATE INDEX article_draft_publications_published_at_idx
    ON article_draft_publications (published_at);
