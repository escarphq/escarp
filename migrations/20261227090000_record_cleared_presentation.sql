CREATE TABLE redaction_cleared_fields (
    subject_id UUID NOT NULL,
    element_id UUID NOT NULL,
    field TEXT NOT NULL,
    redaction_id UUID NOT NULL REFERENCES redactions (id),
    PRIMARY KEY (subject_id, element_id, field, redaction_id),
    CONSTRAINT redaction_cleared_fields_field_check CHECK (field IN ('name', 'description'))
);

CREATE TRIGGER redaction_cleared_fields_immutable
    BEFORE UPDATE OR DELETE ON redaction_cleared_fields
    FOR EACH ROW EXECUTE FUNCTION reject_redaction_record_change();

CREATE TRIGGER redaction_cleared_fields_no_truncate
    BEFORE TRUNCATE ON redaction_cleared_fields
    FOR EACH STATEMENT EXECUTE FUNCTION reject_redaction_record_change();

ALTER TABLE document_drafts
    ADD COLUMN redaction_generation BIGINT NOT NULL DEFAULT 0,
    ADD CONSTRAINT document_drafts_redaction_generation_check CHECK (redaction_generation >= 0);
