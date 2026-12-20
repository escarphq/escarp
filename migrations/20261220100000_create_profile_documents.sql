CREATE TABLE profile_documents (
    identity_id UUID PRIMARY KEY REFERENCES profiles (identity_id) ON DELETE CASCADE,
    revision_id UUID NOT NULL,
    language TEXT NOT NULL,
    visibility TEXT NOT NULL,
    schema_version INTEGER NOT NULL,
    document JSONB NOT NULL,
    published_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT profile_documents_language_check
        CHECK (language ~ '^[a-z]{2,3}(-[A-Z][a-z]{3})?(-([A-Z]{2}|[0-9]{3}))?$'),
    CONSTRAINT profile_documents_visibility_check CHECK (visibility IN ('public', 'private')),
    CONSTRAINT profile_documents_schema_version_check CHECK (schema_version > 0)
);

ALTER TABLE profile_documents ALTER COLUMN document SET COMPRESSION lz4;

CREATE TABLE profile_document_media (
    identity_id UUID NOT NULL REFERENCES profile_documents (identity_id) ON DELETE CASCADE,
    media_id UUID NOT NULL REFERENCES media (id),
    PRIMARY KEY (identity_id, media_id)
);

CREATE INDEX profile_document_media_media_id_idx ON profile_document_media (media_id);

ALTER TABLE document_drafts
    DROP CONSTRAINT document_drafts_kind_check,
    ADD CONSTRAINT document_drafts_kind_check CHECK (kind IN ('article', 'profile'));

CREATE TABLE profile_drafts (
    draft_id UUID PRIMARY KEY,
    kind TEXT NOT NULL,
    owner_id UUID NOT NULL,
    base_revision_id UUID,
    language TEXT NOT NULL,
    CONSTRAINT profile_drafts_draft_fkey
        FOREIGN KEY (draft_id, kind, owner_id)
        REFERENCES document_drafts (id, kind, owner_id)
        ON DELETE CASCADE,
    CONSTRAINT profile_drafts_owner_key UNIQUE (owner_id),
    CONSTRAINT profile_drafts_kind_check CHECK (kind = 'profile'),
    CONSTRAINT profile_drafts_language_check
        CHECK (language ~ '^[a-z]{2,3}(-[A-Z][a-z]{3})?(-([A-Z]{2}|[0-9]{3}))?$')
);

CREATE OR REPLACE FUNCTION check_document_draft_binding() RETURNS trigger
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
        AND NOT EXISTS (SELECT 1 FROM article_drafts WHERE draft_id = draft)
        AND NOT EXISTS (SELECT 1 FROM profile_drafts WHERE draft_id = draft) THEN
        RAISE EXCEPTION 'every draft needs a binding of its kind'
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    RETURN NULL;
END;
$$;

CREATE CONSTRAINT TRIGGER profile_drafts_binding_check
    AFTER DELETE ON profile_drafts
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION check_document_draft_binding();

CREATE TABLE profile_draft_publications (
    draft_id UUID PRIMARY KEY,
    owner_id UUID NOT NULL REFERENCES identities (id) ON DELETE CASCADE,
    draft_version BIGINT NOT NULL,
    revision_id UUID NOT NULL,
    published_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT profile_draft_publications_version_check CHECK (draft_version > 0)
);

CREATE INDEX profile_draft_publications_published_at_idx
    ON profile_draft_publications (published_at);
