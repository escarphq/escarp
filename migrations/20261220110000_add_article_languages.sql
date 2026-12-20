ALTER TABLE articles
    ADD COLUMN language TEXT NOT NULL DEFAULT 'und',
    ADD CONSTRAINT articles_language_check
        CHECK (language ~ '^[a-z]{2,3}(-[A-Z][a-z]{3})?(-([A-Z]{2}|[0-9]{3}))?$');

CREATE INDEX articles_language_updated_idx
    ON articles (language, updated_at DESC, id DESC);

CREATE INDEX articles_language_random_key_idx ON articles (language, random_key);

CREATE TABLE article_language_changes (
    id UUID PRIMARY KEY,
    article_id UUID NOT NULL REFERENCES articles (id),
    previous_language TEXT NOT NULL,
    language TEXT NOT NULL,
    actor_id UUID NOT NULL REFERENCES identities (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT article_language_changes_language_check
        CHECK (language ~ '^[a-z]{2,3}(-[A-Z][a-z]{3})?(-([A-Z]{2}|[0-9]{3}))?$'),
    CONSTRAINT article_language_changes_determined_check CHECK (language <> 'und'),
    CONSTRAINT article_language_changes_difference_check CHECK (language <> previous_language)
);

CREATE INDEX article_language_changes_article_idx
    ON article_language_changes (article_id, id DESC);

CREATE FUNCTION reject_article_language_history_change() RETURNS trigger
    LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'the language history of articles is immutable'
        USING ERRCODE = 'restrict_violation';
END;
$$;

CREATE TRIGGER article_language_changes_immutable
    BEFORE UPDATE OR DELETE ON article_language_changes
    FOR EACH ROW EXECUTE FUNCTION reject_article_language_history_change();

CREATE TRIGGER article_language_changes_no_truncate
    BEFORE TRUNCATE ON article_language_changes
    FOR EACH STATEMENT EXECUTE FUNCTION reject_article_language_history_change();

ALTER TABLE article_drafts
    ADD COLUMN language TEXT,
    ADD CONSTRAINT article_drafts_language_check
        CHECK (
            language IS NULL
            OR (
                article_id IS NULL
                AND language ~ '^[a-z]{2,3}(-[A-Z][a-z]{3})?(-([A-Z]{2}|[0-9]{3}))?$'
            )
        );

CREATE OR REPLACE TRIGGER articles_search_version_advance
    BEFORE UPDATE ON articles
    FOR EACH ROW
    WHEN (
        OLD.head_revision_id IS DISTINCT FROM NEW.head_revision_id
        OR OLD.language IS DISTINCT FROM NEW.language
        OR OLD.search_version IS DISTINCT FROM NEW.search_version
    )
    EXECUTE FUNCTION advance_article_search_version();
