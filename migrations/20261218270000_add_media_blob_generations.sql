LOCK TABLE media, media_variants, media_blobs IN ACCESS EXCLUSIVE MODE;

ALTER TABLE media_blobs
    ADD COLUMN generation UUID NOT NULL DEFAULT '00000000-0000-0000-0000-000000000000';

ALTER TABLE media_blobs ALTER COLUMN generation DROP DEFAULT;

ALTER TABLE media_blobs RENAME COLUMN written_at TO registered_at;

CREATE TABLE media_blob_deletions (
    sha256 BYTEA NOT NULL,
    generation UUID NOT NULL,
    byte_size BIGINT NOT NULL,
    retired_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    next_attempt_at TIMESTAMPTZ NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    last_failure TEXT,
    PRIMARY KEY (sha256, generation),
    CONSTRAINT media_blob_deletions_sha256_check CHECK (octet_length(sha256) = 32),
    CONSTRAINT media_blob_deletions_byte_size_check CHECK (byte_size >= 0),
    CONSTRAINT media_blob_deletions_attempts_check CHECK (attempts >= 0),
    CONSTRAINT media_blob_deletions_last_failure_check CHECK (last_failure ~ '^[a-z][a-z_]*$')
);

CREATE INDEX media_blob_deletions_next_attempt_at_idx ON media_blob_deletions (next_attempt_at);

UPDATE media
SET status = 'pending', available_at = now(), updated_at = now()
WHERE status = 'processing';

WITH retired AS (
    DELETE FROM media_blobs
    WHERE NOT EXISTS (SELECT 1 FROM media WHERE media.sha256 = media_blobs.sha256)
      AND NOT EXISTS (
          SELECT 1 FROM media_variants WHERE media_variants.sha256 = media_blobs.sha256
      )
    RETURNING sha256, generation, byte_size
)
INSERT INTO media_blob_deletions (sha256, generation, byte_size, next_attempt_at)
SELECT sha256, generation, byte_size, now() + interval '24 hours' FROM retired;

WITH replaced AS (
    UPDATE media_blobs
    SET generation = gen_random_uuid()
    WHERE NOT EXISTS (
              SELECT 1 FROM media
              WHERE media.sha256 = media_blobs.sha256 AND media.status <> 'pending'
          )
      AND NOT EXISTS (
          SELECT 1 FROM media_variants WHERE media_variants.sha256 = media_blobs.sha256
      )
    RETURNING sha256, byte_size
)
INSERT INTO media_blob_deletions (sha256, generation, byte_size, next_attempt_at)
SELECT sha256, '00000000-0000-0000-0000-000000000000', byte_size, now() + interval '24 hours'
FROM replaced;

CREATE FUNCTION reject_media_blob_generation_reuse() RETURNS trigger
    LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'media blob generations are never reused or changed'
        USING ERRCODE = 'restrict_violation';
END;
$$;

CREATE TRIGGER media_blobs_generation_new
    BEFORE INSERT ON media_blobs
    FOR EACH ROW
    WHEN (NEW.generation = '00000000-0000-0000-0000-000000000000')
    EXECUTE FUNCTION reject_media_blob_generation_reuse();

CREATE TRIGGER media_blobs_generation_immutable
    BEFORE UPDATE ON media_blobs
    FOR EACH ROW
    WHEN (NEW.generation IS DISTINCT FROM OLD.generation)
    EXECUTE FUNCTION reject_media_blob_generation_reuse();
