CREATE TABLE articles (
    id UUID PRIMARY KEY,
    slug TEXT NOT NULL,
    title TEXT NOT NULL,
    head_revision_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT articles_slug_key UNIQUE (slug),
    CONSTRAINT articles_slug_format_check
        CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND char_length(slug) <= 100),
    CONSTRAINT articles_slug_not_uuid_check
        CHECK (
            slug !~ '^[0-9a-f]{32}$'
            AND slug !~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$'
        ),
    CONSTRAINT articles_title_length_check
        CHECK (char_length(title) BETWEEN 1 AND 300)
);

CREATE TABLE article_revisions (
    id UUID PRIMARY KEY,
    article_id UUID NOT NULL REFERENCES articles (id),
    parent_revision_id UUID,
    author_identity_id UUID NOT NULL REFERENCES identities (id),
    summary TEXT NOT NULL,
    schema_version INTEGER NOT NULL,
    document JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT article_revisions_article_id_id_key UNIQUE (article_id, id),
    CONSTRAINT article_revisions_parent_fkey
        FOREIGN KEY (article_id, parent_revision_id)
        REFERENCES article_revisions (article_id, id),
    CONSTRAINT article_revisions_parent_check
        CHECK (parent_revision_id <> id),
    CONSTRAINT article_revisions_summary_length_check
        CHECK (char_length(summary) <= 500),
    CONSTRAINT article_revisions_schema_version_check
        CHECK (schema_version > 0)
);

ALTER TABLE article_revisions ALTER COLUMN document SET COMPRESSION lz4;

CREATE UNIQUE INDEX article_revisions_root_key
    ON article_revisions (article_id)
    WHERE parent_revision_id IS NULL;

CREATE INDEX article_revisions_author_idx
    ON article_revisions (author_identity_id, created_at);

ALTER TABLE articles
    ADD CONSTRAINT articles_head_revision_fkey
        FOREIGN KEY (id, head_revision_id)
        REFERENCES article_revisions (article_id, id)
        DEFERRABLE INITIALLY DEFERRED;

CREATE FUNCTION reject_article_revision_change() RETURNS trigger
    LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'article revisions are immutable'
        USING ERRCODE = 'restrict_violation';
END;
$$;

CREATE TRIGGER article_revisions_immutable
    BEFORE UPDATE OR DELETE ON article_revisions
    FOR EACH ROW EXECUTE FUNCTION reject_article_revision_change();

CREATE TRIGGER article_revisions_no_truncate
    BEFORE TRUNCATE ON article_revisions
    FOR EACH STATEMENT EXECUTE FUNCTION reject_article_revision_change();
