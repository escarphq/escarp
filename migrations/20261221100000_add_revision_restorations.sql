ALTER TABLE article_revisions
    ADD COLUMN restored_from_revision_id UUID,
    ADD CONSTRAINT article_revisions_restored_from_fkey
        FOREIGN KEY (article_id, restored_from_revision_id)
        REFERENCES article_revisions (article_id, id),
    ADD CONSTRAINT article_revisions_restored_from_check
        CHECK (
            restored_from_revision_id IS NULL
            OR (
                parent_revision_id IS NOT NULL
                AND restored_from_revision_id <> id
                AND restored_from_revision_id <> parent_revision_id
            )
        );

CREATE INDEX article_revisions_restorations_idx
    ON article_revisions (author_identity_id, created_at)
    WHERE restored_from_revision_id IS NOT NULL;
