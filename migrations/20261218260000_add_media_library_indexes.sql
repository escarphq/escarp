CREATE INDEX media_owner_library_idx ON media (owner_id, id DESC);

CREATE INDEX media_public_library_idx
    ON media (published_at DESC, id DESC)
    WHERE status = 'ready' AND visibility = 'public';

CREATE INDEX media_public_search_idx
    ON media USING gin (to_tsvector('simple', description || ' ' || creator))
    WHERE status = 'ready' AND visibility = 'public';
