CREATE TABLE article_watches (
    identity_id UUID NOT NULL REFERENCES identities (id) ON DELETE CASCADE,
    article_id UUID NOT NULL REFERENCES articles (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (identity_id, article_id)
);

CREATE INDEX article_watches_listing_idx
    ON article_watches (identity_id, created_at DESC, article_id DESC);

CREATE TABLE notification_reads (
    identity_id UUID PRIMARY KEY REFERENCES identities (id) ON DELETE CASCADE,
    read_created_at TIMESTAMPTZ NOT NULL,
    read_id UUID NOT NULL
);

ALTER TABLE article_comments ADD COLUMN parent_author_id UUID;

UPDATE article_comments AS replies
SET parent_author_id = parents.author_identity_id
FROM article_comments AS parents
WHERE parents.id = replies.parent_id;

ALTER TABLE article_comments
    ADD CONSTRAINT article_comments_parent_author_check
        CHECK ((parent_id IS NULL) = (parent_author_id IS NULL));

CREATE INDEX article_comments_received_replies_idx
    ON article_comments (parent_author_id, created_at DESC, id DESC)
    WHERE parent_author_id IS NOT NULL AND deletion IS NULL;

CREATE INDEX article_comments_visible_idx
    ON article_comments (article_id, created_at DESC, id DESC)
    INCLUDE (author_identity_id, parent_author_id)
    WHERE deletion IS NULL;

CREATE INDEX article_revisions_published_idx
    ON article_revisions (article_id, created_at DESC, id DESC)
    INCLUDE (author_identity_id);
