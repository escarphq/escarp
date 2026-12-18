CREATE TABLE audit_log_entries (
    id UUID PRIMARY KEY,
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    actor_id UUID,
    action TEXT NOT NULL,
    target_type TEXT NOT NULL,
    target_id UUID NOT NULL,
    details JSONB NOT NULL DEFAULT '{}',
    CONSTRAINT audit_log_entries_action_format_check
        CHECK (action ~ '^[a-z][a-z_]*(\.[a-z][a-z_]*)+$'),
    CONSTRAINT audit_log_entries_target_type_format_check
        CHECK (target_type ~ '^[a-z][a-z_]*$'),
    CONSTRAINT audit_log_entries_details_object_check
        CHECK (jsonb_typeof(details) = 'object')
);

CREATE FUNCTION reject_audit_log_entry_changes() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'audit log entries are immutable'
        USING ERRCODE = 'insufficient_privilege';
END;
$$;

CREATE TRIGGER audit_log_entries_immutable
    BEFORE UPDATE OR DELETE ON audit_log_entries
    FOR EACH ROW EXECUTE FUNCTION reject_audit_log_entry_changes();

CREATE TRIGGER audit_log_entries_not_truncated
    BEFORE TRUNCATE ON audit_log_entries
    FOR EACH STATEMENT EXECUTE FUNCTION reject_audit_log_entry_changes();
