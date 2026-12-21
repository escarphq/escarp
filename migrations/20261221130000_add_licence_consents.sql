ALTER TABLE article_revisions
    ADD COLUMN licence_key TEXT,
    ADD COLUMN licence_terms_version TEXT,
    ADD CONSTRAINT article_revisions_licence_check
        CHECK ((licence_key IS NULL) = (licence_terms_version IS NULL));

ALTER TABLE profile_documents
    ADD COLUMN licence_key TEXT,
    ADD COLUMN licence_terms_version TEXT,
    ADD CONSTRAINT profile_documents_licence_check
        CHECK ((licence_key IS NULL) = (licence_terms_version IS NULL));

CREATE TABLE article_licence_consents (
    id UUID PRIMARY KEY,
    account_id UUID NOT NULL,
    article_id UUID NOT NULL REFERENCES articles (id),
    licence_key TEXT NOT NULL,
    terms_version TEXT NOT NULL,
    revision_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT article_licence_consents_revision_fkey
        FOREIGN KEY (article_id, revision_id) REFERENCES article_revisions (article_id, id),
    CONSTRAINT article_licence_consents_unique
        UNIQUE (account_id, article_id, licence_key, terms_version)
);

CREATE TABLE profile_licence_consents (
    id UUID PRIMARY KEY,
    account_id UUID NOT NULL,
    licence_key TEXT NOT NULL,
    terms_version TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT profile_licence_consents_unique
        UNIQUE (account_id, licence_key, terms_version)
);

CREATE FUNCTION reject_licence_consent_changes() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'licence consents are immutable'
        USING ERRCODE = 'insufficient_privilege';
END;
$$;

CREATE TRIGGER article_licence_consents_immutable
    BEFORE UPDATE OR DELETE ON article_licence_consents
    FOR EACH ROW EXECUTE FUNCTION reject_licence_consent_changes();

CREATE TRIGGER article_licence_consents_not_truncated
    BEFORE TRUNCATE ON article_licence_consents
    FOR EACH STATEMENT EXECUTE FUNCTION reject_licence_consent_changes();

CREATE TRIGGER profile_licence_consents_immutable
    BEFORE UPDATE OR DELETE ON profile_licence_consents
    FOR EACH ROW EXECUTE FUNCTION reject_licence_consent_changes();

CREATE TRIGGER profile_licence_consents_not_truncated
    BEFORE TRUNCATE ON profile_licence_consents
    FOR EACH STATEMENT EXECUTE FUNCTION reject_licence_consent_changes();
