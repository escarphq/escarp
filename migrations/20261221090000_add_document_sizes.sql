ALTER TABLE article_revisions
    ADD COLUMN document_bytes INTEGER NOT NULL
        GENERATED ALWAYS AS (octet_length(document::text)) STORED;

ALTER TABLE profile_documents
    ADD COLUMN document_bytes INTEGER NOT NULL
        GENERATED ALWAYS AS (octet_length(document::text)) STORED;
