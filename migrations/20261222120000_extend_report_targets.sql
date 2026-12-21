ALTER TABLE report_cases
    ADD COLUMN target_type TEXT,
    ADD COLUMN target_id UUID,
    ADD CONSTRAINT report_cases_target_type_check
        CHECK (target_type IN ('article', 'revision', 'account', 'comment', 'media')),
    ADD CONSTRAINT report_cases_target_check
        CHECK ((target_type IS NULL) = (target_id IS NULL));

ALTER TABLE report_case_files ADD COLUMN reported_comment BYTEA;

CREATE INDEX audit_log_entries_actor_idx ON audit_log_entries (actor_id, id DESC);
CREATE INDEX audit_log_entries_action_idx ON audit_log_entries (action, id DESC);
CREATE INDEX audit_log_entries_domain_idx
    ON audit_log_entries (split_part(action, '.', 1), id DESC);
CREATE INDEX audit_log_entries_target_type_idx ON audit_log_entries (target_type, id DESC);
CREATE INDEX audit_log_entries_target_idx ON audit_log_entries (target_id, id DESC);
CREATE INDEX audit_log_entries_occurred_at_idx ON audit_log_entries (occurred_at);

CREATE INDEX identities_username_prefix_idx ON identities (username text_pattern_ops);
