ALTER TABLE redaction_register_outbox
    ADD COLUMN body BYTEA;

CREATE FUNCTION reject_register_entry_body_change() RETURNS trigger
    LANGUAGE plpgsql
AS $$
BEGIN
    IF OLD.body IS NOT NULL AND NEW.body IS DISTINCT FROM OLD.body THEN
        RAISE EXCEPTION 'takedown register entry bodies are immutable'
            USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER redaction_register_outbox_body_immutable
    BEFORE UPDATE OF body ON redaction_register_outbox
    FOR EACH ROW EXECUTE FUNCTION reject_register_entry_body_change();
