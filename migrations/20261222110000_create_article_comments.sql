CREATE TABLE article_comments (
    id UUID PRIMARY KEY,
    article_id UUID NOT NULL REFERENCES articles (id),
    parent_id UUID,
    author_identity_id UUID NOT NULL REFERENCES identities (id),
    body JSONB,
    version BIGINT NOT NULL DEFAULT 1,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    edited_at TIMESTAMPTZ,
    deletion TEXT,
    deleted_at TIMESTAMPTZ,
    is_reply BOOLEAN NOT NULL GENERATED ALWAYS AS (parent_id IS NOT NULL) STORED,
    parent_is_reply BOOLEAN
        GENERATED ALWAYS AS (CASE WHEN parent_id IS NOT NULL THEN false END) STORED,
    CONSTRAINT article_comments_thread_key UNIQUE (article_id, id, is_reply),
    CONSTRAINT article_comments_parent_fkey
        FOREIGN KEY (article_id, parent_id, parent_is_reply)
        REFERENCES article_comments (article_id, id, is_reply),
    CONSTRAINT article_comments_version_check CHECK (version > 0),
    CONSTRAINT article_comments_body_array_check CHECK (jsonb_typeof(body) = 'array'),
    CONSTRAINT article_comments_deletion_check CHECK (deletion IN ('author', 'moderator')),
    CONSTRAINT article_comments_deleted_at_check
        CHECK ((deletion IS NULL) = (deleted_at IS NULL)),
    CONSTRAINT article_comments_visible_body_check
        CHECK (body IS NOT NULL OR deletion IS NOT NULL),
    CONSTRAINT article_comments_author_deletion_check
        CHECK (deletion <> 'author' OR body IS NULL)
);

CREATE INDEX article_comments_threads_idx
    ON article_comments (article_id, created_at DESC, id DESC)
    WHERE parent_id IS NULL;

CREATE INDEX article_comments_visible_replies_idx
    ON article_comments (parent_id, created_at, id)
    WHERE parent_id IS NOT NULL AND deletion IS NULL;

CREATE INDEX article_comments_author_idx
    ON article_comments (author_identity_id, created_at DESC);

CREATE FUNCTION reject_erased_comment_body() RETURNS trigger
    LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'erased comments cannot receive a body again'
        USING ERRCODE = 'restrict_violation';
END;
$$;

CREATE TRIGGER article_comments_erasure_is_final
    BEFORE UPDATE ON article_comments
    FOR EACH ROW
    WHEN (OLD.body IS NULL AND NEW.body IS NOT NULL)
    EXECUTE FUNCTION reject_erased_comment_body();
