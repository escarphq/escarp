CREATE INDEX article_comments_moderation_idx
    ON article_comments (created_at DESC, id DESC);

CREATE INDEX article_comments_article_moderation_idx
    ON article_comments (article_id, created_at DESC, id DESC);
