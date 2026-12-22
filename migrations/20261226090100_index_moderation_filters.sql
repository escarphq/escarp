CREATE INDEX article_comments_deleted_moderation_idx
    ON article_comments (created_at DESC, id DESC)
    WHERE deletion IS NOT NULL;

CREATE INDEX users_verified_created_idx
    ON users (created_at DESC, id DESC)
    WHERE verification_deadline IS NULL;

CREATE INDEX media_unavailable_idx
    ON media (id DESC)
    WHERE status IN ('removed', 'failed');
