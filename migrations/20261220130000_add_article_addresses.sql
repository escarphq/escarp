LOCK TABLE articles IN ACCESS EXCLUSIVE MODE;

CREATE TABLE article_addresses (
    language TEXT NOT NULL,
    slug TEXT NOT NULL,
    article_id UUID NOT NULL REFERENCES articles (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (language, slug),
    CONSTRAINT article_addresses_article_key UNIQUE (article_id, language, slug),
    CONSTRAINT article_addresses_language_check
        CHECK (language ~ '^[a-z]{2,3}(-[A-Z][a-z]{3})?(-([A-Z]{2}|[0-9]{3}))?$'),
    CONSTRAINT article_addresses_slug_check
        CHECK (
            slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$'
            AND char_length(slug) <= 100
            AND slug !~ '^[0-9a-f]{32}$'
            AND slug !~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$'
        )
);

INSERT INTO article_addresses (language, slug, article_id)
SELECT 'und', slug, id FROM articles;

INSERT INTO article_addresses (language, slug, article_id)
SELECT language, slug, id FROM articles WHERE language <> 'und';

ALTER TABLE articles
    DROP CONSTRAINT articles_slug_key,
    DROP CONSTRAINT articles_slug_not_reserved_check,
    ADD CONSTRAINT articles_address_fkey
        FOREIGN KEY (id, language, slug)
        REFERENCES article_addresses (article_id, language, slug)
        DEFERRABLE INITIALLY DEFERRED;

CREATE TABLE article_address_changes (
    id UUID PRIMARY KEY,
    article_id UUID NOT NULL REFERENCES articles (id),
    previous_language TEXT NOT NULL,
    previous_slug TEXT NOT NULL,
    language TEXT NOT NULL,
    slug TEXT NOT NULL,
    claims_address BOOLEAN NOT NULL,
    reason TEXT,
    actor_id UUID NOT NULL REFERENCES identities (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT article_address_changes_previous_address_fkey
        FOREIGN KEY (article_id, previous_language, previous_slug)
        REFERENCES article_addresses (article_id, language, slug),
    CONSTRAINT article_address_changes_address_fkey
        FOREIGN KEY (article_id, language, slug)
        REFERENCES article_addresses (article_id, language, slug),
    CONSTRAINT article_address_changes_determined_check CHECK (language <> 'und'),
    CONSTRAINT article_address_changes_difference_check
        CHECK (language <> previous_language OR slug <> previous_slug),
    CONSTRAINT article_address_changes_reason_check
        CHECK ((reason IS NULL) = (slug = previous_slug)),
    CONSTRAINT article_address_changes_reason_length_check
        CHECK (char_length(reason) BETWEEN 1 AND 200)
);

CREATE INDEX article_address_changes_article_idx
    ON article_address_changes (article_id, id DESC);

CREATE INDEX article_address_changes_actor_idx
    ON article_address_changes (actor_id, created_at);

CREATE FUNCTION reject_article_address_history_change() RETURNS trigger
    LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'the addresses of articles and their history are immutable'
        USING ERRCODE = 'restrict_violation';
END;
$$;

CREATE TRIGGER article_addresses_immutable
    BEFORE UPDATE OR DELETE ON article_addresses
    FOR EACH ROW EXECUTE FUNCTION reject_article_address_history_change();

CREATE TRIGGER article_addresses_no_truncate
    BEFORE TRUNCATE ON article_addresses
    FOR EACH STATEMENT EXECUTE FUNCTION reject_article_address_history_change();

CREATE TRIGGER article_address_changes_immutable
    BEFORE UPDATE OR DELETE ON article_address_changes
    FOR EACH ROW EXECUTE FUNCTION reject_article_address_history_change();

CREATE TRIGGER article_address_changes_no_truncate
    BEFORE TRUNCATE ON article_address_changes
    FOR EACH STATEMENT EXECUTE FUNCTION reject_article_address_history_change();

ALTER TABLE article_drafts
    DROP CONSTRAINT article_drafts_proposed_slug_check,
    ADD CONSTRAINT article_drafts_proposed_slug_check
        CHECK (
            proposed_slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$'
            AND char_length(proposed_slug) <= 100
            AND proposed_slug !~ '^[0-9a-f]{32}$'
            AND proposed_slug !~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$'
        );
