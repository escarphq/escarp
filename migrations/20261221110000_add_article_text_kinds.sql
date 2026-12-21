ALTER TABLE articles
    ADD COLUMN text_kind TEXT NOT NULL DEFAULT 'article',
    ADD CONSTRAINT articles_text_kind_check
        CHECK (text_kind IN ('article', 'essay', 'curatorial', 'interpretation', 'fiction'));

CREATE TABLE article_text_kind_changes (
    id UUID PRIMARY KEY,
    article_id UUID NOT NULL REFERENCES articles (id),
    previous_text_kind TEXT NOT NULL,
    text_kind TEXT NOT NULL,
    actor_id UUID NOT NULL REFERENCES identities (id),
    after_revision_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT article_text_kind_changes_revision_fkey
        FOREIGN KEY (article_id, after_revision_id)
        REFERENCES article_revisions (article_id, id),
    CONSTRAINT article_text_kind_changes_previous_check
        CHECK (previous_text_kind IN ('article', 'essay', 'curatorial', 'interpretation', 'fiction')),
    CONSTRAINT article_text_kind_changes_text_kind_check
        CHECK (text_kind IN ('article', 'essay', 'curatorial', 'interpretation', 'fiction')),
    CONSTRAINT article_text_kind_changes_difference_check CHECK (text_kind <> previous_text_kind)
);

CREATE INDEX article_text_kind_changes_article_idx
    ON article_text_kind_changes (article_id, id DESC);

CREATE INDEX article_text_kind_changes_actor_idx
    ON article_text_kind_changes (actor_id, created_at DESC);

CREATE FUNCTION reject_article_text_kind_history_change() RETURNS trigger
    LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'the text kind history of articles is immutable'
        USING ERRCODE = 'restrict_violation';
END;
$$;

CREATE TRIGGER article_text_kind_changes_immutable
    BEFORE UPDATE OR DELETE ON article_text_kind_changes
    FOR EACH ROW EXECUTE FUNCTION reject_article_text_kind_history_change();

CREATE TRIGGER article_text_kind_changes_no_truncate
    BEFORE TRUNCATE ON article_text_kind_changes
    FOR EACH STATEMENT EXECUTE FUNCTION reject_article_text_kind_history_change();

ALTER TABLE article_drafts
    ADD COLUMN text_kind TEXT,
    ADD CONSTRAINT article_drafts_text_kind_check
        CHECK (
            text_kind IS NULL
            OR (
                article_id IS NULL
                AND text_kind IN ('article', 'essay', 'curatorial', 'interpretation', 'fiction')
            )
        );
