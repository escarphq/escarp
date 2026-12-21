CREATE TABLE report_case_counters (
    year INTEGER PRIMARY KEY,
    last_number INTEGER NOT NULL CHECK (last_number > 0)
);

CREATE TABLE report_cases (
    id UUID PRIMARY KEY,
    case_reference TEXT NOT NULL UNIQUE,
    category TEXT NOT NULL
        CHECK (category IN ('copyright', 'privacy', 'personality_rights', 'other')),
    status TEXT NOT NULL DEFAULT 'received'
        CHECK (status IN ('received', 'acknowledged', 'in_review', 'decided', 'closed')),
    urgency TEXT CHECK (urgency IN ('normal', 'urgent')),
    decision TEXT CHECK (decision IN (
        'no_action', 'edited', 'media_removed', 'text_redacted', 'rejected_unfounded', 'other'
    )),
    affected JSONB NOT NULL DEFAULT '{"articles": [], "revisions": [], "media": []}',
    assigned_to UUID,
    received_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    acknowledged_at TIMESTAMPTZ,
    assessed_at TIMESTAMPTZ,
    decided_at TIMESTAMPTZ,
    closed_at TIMESTAMPTZ,
    case_file_deleted_at TIMESTAMPTZ,
    CONSTRAINT report_cases_affected_object_check CHECK (jsonb_typeof(affected) = 'object')
);

CREATE INDEX report_cases_status_idx ON report_cases (status, id DESC);

CREATE TABLE report_case_files (
    case_id UUID PRIMARY KEY REFERENCES report_cases (id),
    target_url BYTEA NOT NULL,
    description BYTEA NOT NULL,
    contact_email BYTEA NOT NULL
);

CREATE TABLE report_case_events (
    id UUID PRIMARY KEY,
    case_id UUID NOT NULL REFERENCES report_cases (id),
    kind TEXT NOT NULL CHECK (kind IN (
        'received', 'acknowledged', 'assessment', 'urgency_set', 'assigned', 'decided',
        'reporter_informed', 'authors_informed', 'note', 'closed', 'reopened',
        'case_file_deleted'
    )),
    actor_id UUID,
    status_after TEXT NOT NULL
        CHECK (status_after IN ('received', 'acknowledged', 'in_review', 'decided', 'closed')),
    urgency TEXT CHECK (urgency IN ('normal', 'urgent')),
    decision TEXT CHECK (decision IN (
        'no_action', 'edited', 'media_removed', 'text_redacted', 'rejected_unfounded', 'other'
    )),
    assigned_to UUID,
    has_note BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT report_case_events_actor_check CHECK ((actor_id IS NULL) = (kind = 'received'))
);

CREATE INDEX report_case_events_case_idx ON report_case_events (case_id, id);

CREATE TABLE report_case_notes (
    event_id UUID PRIMARY KEY REFERENCES report_case_events (id),
    case_id UUID NOT NULL REFERENCES report_cases (id),
    note BYTEA NOT NULL
);

CREATE INDEX report_case_notes_case_idx ON report_case_notes (case_id);

CREATE FUNCTION reject_report_case_event_changes() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'report case events are immutable'
        USING ERRCODE = 'insufficient_privilege';
END;
$$;

CREATE TRIGGER report_case_events_immutable
    BEFORE UPDATE OR DELETE ON report_case_events
    FOR EACH ROW EXECUTE FUNCTION reject_report_case_event_changes();

CREATE TRIGGER report_case_events_not_truncated
    BEFORE TRUNCATE ON report_case_events
    FOR EACH STATEMENT EXECUTE FUNCTION reject_report_case_event_changes();
