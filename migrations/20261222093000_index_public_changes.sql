CREATE INDEX article_revisions_change_kind_idx
    ON article_revisions (
        (CASE
            WHEN restored_from_revision_id IS NOT NULL THEN 'restored'
            WHEN reverted_revision_id IS NOT NULL THEN 'reverted'
            WHEN parent_revision_id IS NOT NULL THEN 'edited'
            WHEN translation_source_revision_id IS NOT NULL THEN 'translated'
            ELSE 'created'
        END),
        id
    );

CREATE INDEX article_revisions_author_change_kind_idx
    ON article_revisions (
        author_identity_id,
        (CASE
            WHEN restored_from_revision_id IS NOT NULL THEN 'restored'
            WHEN reverted_revision_id IS NOT NULL THEN 'reverted'
            WHEN parent_revision_id IS NOT NULL THEN 'edited'
            WHEN translation_source_revision_id IS NOT NULL THEN 'translated'
            ELSE 'created'
        END),
        id
    );

CREATE INDEX article_address_changes_change_kind_idx
    ON article_address_changes (
        (CASE
            WHEN language <> previous_language THEN 'language_changed'
            ELSE 'address_changed'
        END),
        id
    );

CREATE INDEX article_address_changes_actor_change_kind_idx
    ON article_address_changes (
        actor_id,
        (CASE
            WHEN language <> previous_language THEN 'language_changed'
            ELSE 'address_changed'
        END),
        id
    );

CREATE INDEX article_language_changes_actor_idx
    ON article_language_changes (actor_id, id);

CREATE INDEX article_text_kind_changes_actor_id_idx
    ON article_text_kind_changes (actor_id, id);

CREATE INDEX article_translation_changes_action_idx
    ON article_translation_changes (action, id);

CREATE INDEX article_translation_changes_actor_action_idx
    ON article_translation_changes (actor_id, action, id);
