ALTER TABLE article_revisions
    ADD COLUMN reverted_revision_id UUID,
    ADD CONSTRAINT article_revisions_reverted_fkey
        FOREIGN KEY (article_id, reverted_revision_id)
        REFERENCES article_revisions (article_id, id),
    ADD CONSTRAINT article_revisions_reverted_check
        CHECK (
            reverted_revision_id IS NULL
            OR (
                parent_revision_id IS NOT NULL
                AND restored_from_revision_id IS NULL
                AND reverted_revision_id <> id
            )
        );
