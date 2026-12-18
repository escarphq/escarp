CREATE INDEX articles_recently_updated_idx ON articles (updated_at DESC, id DESC);

ALTER TABLE articles ADD COLUMN random_key DOUBLE PRECISION NOT NULL DEFAULT random();

CREATE INDEX articles_random_key_idx ON articles (random_key);

ALTER TABLE articles
    ADD CONSTRAINT articles_slug_not_reserved_check CHECK (slug <> 'random') NOT VALID;
