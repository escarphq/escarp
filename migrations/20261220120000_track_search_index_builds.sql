ALTER TABLE article_search_indexes
    ADD COLUMN build_attempt BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN failures INTEGER NOT NULL DEFAULT 0,
    ADD CONSTRAINT article_search_indexes_build_attempt_check CHECK (build_attempt >= 0),
    ADD CONSTRAINT article_search_indexes_failures_check CHECK (failures >= 0);
