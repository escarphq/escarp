ALTER TABLE articles
    ADD COLUMN translation_group_id UUID,
    ADD CONSTRAINT articles_translation_group_language_check
        CHECK (translation_group_id IS NULL OR language <> 'und');

CREATE UNIQUE INDEX articles_translation_group_language_key
    ON articles (translation_group_id, language)
    WHERE translation_group_id IS NOT NULL;

ALTER TABLE article_revisions
    ADD COLUMN translation_source_revision_id UUID,
    ADD CONSTRAINT article_revisions_translation_source_fkey
        FOREIGN KEY (translation_source_revision_id) REFERENCES article_revisions (id),
    ADD CONSTRAINT article_revisions_translation_source_check
        CHECK (
            translation_source_revision_id IS NULL
            OR (parent_revision_id IS NULL AND translation_source_revision_id <> id)
        );

ALTER TABLE article_drafts
    ADD COLUMN translation_source_revision_id UUID,
    ADD CONSTRAINT article_drafts_translation_source_fkey
        FOREIGN KEY (translation_source_revision_id) REFERENCES article_revisions (id),
    ADD CONSTRAINT article_drafts_translation_source_check
        CHECK (translation_source_revision_id IS NULL OR article_id IS NULL);

CREATE OR REPLACE FUNCTION reject_article_draft_rebinding() RETURNS trigger
    LANGUAGE plpgsql
AS $$
BEGIN
    IF NEW.draft_id IS DISTINCT FROM OLD.draft_id
        OR NEW.kind IS DISTINCT FROM OLD.kind
        OR NEW.owner_id IS DISTINCT FROM OLD.owner_id
        OR NEW.article_id IS DISTINCT FROM OLD.article_id
        OR NEW.translation_source_revision_id
            IS DISTINCT FROM OLD.translation_source_revision_id THEN
        RAISE EXCEPTION 'the article and the translation source of a draft cannot change'
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TABLE article_translation_changes (
    id UUID PRIMARY KEY,
    group_id UUID NOT NULL,
    action TEXT NOT NULL,
    article_id UUID NOT NULL REFERENCES articles (id),
    linked_article_id UUID REFERENCES articles (id),
    actor_id UUID NOT NULL REFERENCES identities (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT article_translation_changes_action_check
        CHECK (action IN ('translated', 'linked', 'unlinked')),
    CONSTRAINT article_translation_changes_linked_article_check
        CHECK ((action = 'unlinked') = (linked_article_id IS NULL)),
    CONSTRAINT article_translation_changes_difference_check
        CHECK (linked_article_id <> article_id)
);

CREATE INDEX article_translation_changes_group_idx
    ON article_translation_changes (group_id, id DESC);

CREATE INDEX article_translation_changes_article_idx
    ON article_translation_changes (article_id);

CREATE INDEX article_translation_changes_linked_article_idx
    ON article_translation_changes (linked_article_id)
    WHERE linked_article_id IS NOT NULL;

CREATE INDEX article_translation_changes_actor_idx
    ON article_translation_changes (actor_id, created_at);

CREATE FUNCTION reject_article_translation_history_change() RETURNS trigger
    LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'the history of article translations is immutable'
        USING ERRCODE = 'restrict_violation';
END;
$$;

CREATE TRIGGER article_translation_changes_immutable
    BEFORE UPDATE OR DELETE ON article_translation_changes
    FOR EACH ROW EXECUTE FUNCTION reject_article_translation_history_change();

CREATE TRIGGER article_translation_changes_no_truncate
    BEFORE TRUNCATE ON article_translation_changes
    FOR EACH STATEMENT EXECUTE FUNCTION reject_article_translation_history_change();
