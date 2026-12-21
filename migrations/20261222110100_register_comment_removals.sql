CREATE TABLE comment_removal_events (
    id UUID PRIMARY KEY,
    comment_id UUID NOT NULL,
    sequence BIGINT NOT NULL,
    state TEXT NOT NULL,
    deletion TEXT,
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT comment_removal_events_sequence_check CHECK (sequence > 0),
    CONSTRAINT comment_removal_events_state_check
        CHECK (state IN ('hidden', 'erased', 'visible')),
    CONSTRAINT comment_removal_events_deletion_check
        CHECK (
            CASE state
                WHEN 'visible' THEN deletion IS NULL
                WHEN 'hidden' THEN deletion IS NOT DISTINCT FROM 'moderator'
                ELSE deletion IS NOT NULL AND deletion IN ('author', 'moderator')
            END
        )
);

CREATE INDEX comment_removal_events_comment_idx
    ON comment_removal_events (comment_id, sequence DESC);

CREATE TRIGGER comment_removal_events_immutable
    BEFORE UPDATE OR DELETE ON comment_removal_events
    FOR EACH ROW EXECUTE FUNCTION reject_redaction_record_change();

CREATE TRIGGER comment_removal_events_no_truncate
    BEFORE TRUNCATE ON comment_removal_events
    FOR EACH STATEMENT EXECUTE FUNCTION reject_redaction_record_change();

ALTER TABLE redaction_register_outbox
    DROP CONSTRAINT redaction_register_outbox_kind_check,
    ADD CONSTRAINT redaction_register_outbox_kind_check
        CHECK (kind IN ('redaction', 'media_removal', 'comment_removal'));

ALTER TABLE redaction_outstanding
    DROP CONSTRAINT redaction_outstanding_kind_check,
    ADD CONSTRAINT redaction_outstanding_kind_check
        CHECK (kind IN ('redaction', 'media_removal', 'comment_removal', 'replay'));

INSERT INTO comment_removal_events (id, comment_id, sequence, state, deletion, occurred_at)
SELECT gen_random_uuid(),
       id,
       1,
       CASE WHEN body IS NULL THEN 'erased' ELSE 'hidden' END,
       deletion,
       deleted_at
FROM article_comments
WHERE deletion IS NOT NULL;
