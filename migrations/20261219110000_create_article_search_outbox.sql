CREATE SEQUENCE article_search_version_seq;

ALTER TABLE articles
    ADD COLUMN search_version BIGINT NOT NULL DEFAULT nextval('article_search_version_seq');

ALTER SEQUENCE article_search_version_seq OWNED BY articles.search_version;

CREATE TABLE article_search_outbox (
    article_id UUID PRIMARY KEY REFERENCES articles (id) ON DELETE CASCADE,
    search_version BIGINT NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    available_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT article_search_outbox_attempts_check CHECK (attempts >= 0)
);

CREATE INDEX article_search_outbox_available_at_idx ON article_search_outbox (available_at);

CREATE TABLE article_search_indexes (
    name TEXT PRIMARY KEY,
    structure TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'building',
    last_article_id UUID,
    indexed_version BIGINT NOT NULL DEFAULT 0,
    lease_expires_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    retired_at TIMESTAMPTZ,
    CONSTRAINT article_search_indexes_state_check
        CHECK (state IN ('building', 'active', 'retired')),
    CONSTRAINT article_search_indexes_retired_at_check
        CHECK ((state = 'retired') = (retired_at IS NOT NULL))
);

CREATE UNIQUE INDEX article_search_indexes_building_key
    ON article_search_indexes (state)
    WHERE state = 'building';

CREATE UNIQUE INDEX article_search_indexes_active_key
    ON article_search_indexes (state)
    WHERE state = 'active';

CREATE FUNCTION advance_article_search_version() RETURNS trigger
    LANGUAGE plpgsql
AS $$
BEGIN
    NEW.search_version := nextval('article_search_version_seq');
    RETURN NEW;
END;
$$;

CREATE TRIGGER articles_search_version_advance
    BEFORE UPDATE ON articles
    FOR EACH ROW
    WHEN (
        OLD.head_revision_id IS DISTINCT FROM NEW.head_revision_id
        OR OLD.search_version IS DISTINCT FROM NEW.search_version
    )
    EXECUTE FUNCTION advance_article_search_version();

CREATE FUNCTION enqueue_article_search_update() RETURNS trigger
    LANGUAGE plpgsql
AS $$
BEGIN
    INSERT INTO article_search_outbox (article_id, search_version)
    VALUES (NEW.id, NEW.search_version)
    ON CONFLICT (article_id) DO UPDATE
    SET search_version = excluded.search_version,
        attempts = 0,
        available_at = excluded.available_at;
    RETURN NULL;
END;
$$;

CREATE TRIGGER articles_search_outbox_insert
    AFTER INSERT ON articles
    FOR EACH ROW EXECUTE FUNCTION enqueue_article_search_update();

CREATE TRIGGER articles_search_outbox_update
    AFTER UPDATE ON articles
    FOR EACH ROW
    WHEN (OLD.search_version IS DISTINCT FROM NEW.search_version)
    EXECUTE FUNCTION enqueue_article_search_update();
