CREATE TABLE media_blobs (
    sha256 BYTEA PRIMARY KEY,
    byte_size BIGINT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    written_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT media_blobs_sha256_check CHECK (octet_length(sha256) = 32),
    CONSTRAINT media_blobs_byte_size_check CHECK (byte_size >= 0)
);

CREATE TABLE media (
    id UUID PRIMARY KEY,
    owner_id UUID NOT NULL REFERENCES identities (id),
    status TEXT NOT NULL,
    visibility TEXT NOT NULL DEFAULT 'unpublished',
    content_type TEXT,
    byte_size BIGINT NOT NULL,
    sha256 BYTEA REFERENCES media_blobs (sha256),
    width INTEGER,
    height INTEGER,
    description TEXT NOT NULL DEFAULT '',
    creator TEXT NOT NULL DEFAULT '',
    source_url TEXT,
    license TEXT,
    failure TEXT,
    removal_reason TEXT,
    attempts INTEGER NOT NULL DEFAULT 0,
    available_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    released_at TIMESTAMPTZ,
    published_at TIMESTAMPTZ,
    removed_at TIMESTAMPTZ,
    CONSTRAINT media_status_check
        CHECK (status IN ('uploading', 'pending', 'processing', 'ready', 'failed', 'removed')),
    CONSTRAINT media_visibility_check
        CHECK (visibility IN ('unpublished', 'public')),
    CONSTRAINT media_content_type_check
        CHECK (content_type IN ('image/jpeg', 'image/png', 'image/webp')),
    CONSTRAINT media_uploaded_check
        CHECK (status = 'uploading' OR (content_type IS NOT NULL AND sha256 IS NOT NULL)),
    CONSTRAINT media_byte_size_check CHECK (byte_size >= 0),
    CONSTRAINT media_sha256_check CHECK (octet_length(sha256) = 32),
    CONSTRAINT media_dimensions_check
        CHECK ((width IS NULL) = (height IS NULL) AND width > 0 AND height > 0),
    CONSTRAINT media_ready_dimensions_check
        CHECK (status <> 'ready' OR width IS NOT NULL),
    CONSTRAINT media_published_check
        CHECK ((visibility = 'public') = (published_at IS NOT NULL)),
    CONSTRAINT media_released_check
        CHECK (released_at IS NULL OR (license IS NOT NULL AND status IN ('ready', 'removed'))),
    CONSTRAINT media_public_released_check
        CHECK (visibility = 'unpublished' OR released_at IS NOT NULL),
    CONSTRAINT media_public_status_check
        CHECK (visibility = 'unpublished' OR status IN ('ready', 'removed')),
    CONSTRAINT media_failure_check
        CHECK ((status = 'failed') = (failure IS NOT NULL) AND failure ~ '^[a-z][a-z_]*$'),
    CONSTRAINT media_removed_check
        CHECK (
            (status = 'removed') = (removed_at IS NOT NULL)
            AND (status = 'removed') = (removal_reason IS NOT NULL)
        ),
    CONSTRAINT media_removal_reason_check
        CHECK (removal_reason IN ('copyright', 'illegal', 'privacy', 'other')),
    CONSTRAINT media_attempts_check CHECK (attempts >= 0),
    CONSTRAINT media_description_length_check CHECK (char_length(description) <= 2000),
    CONSTRAINT media_creator_length_check CHECK (char_length(creator) <= 300),
    CONSTRAINT media_license_check CHECK (license ~ '^[A-Za-z0-9][A-Za-z0-9.-]{0,49}$'),
    CONSTRAINT media_source_url_length_check CHECK (char_length(source_url) <= 2000)
);

CREATE INDEX media_owner_id_idx ON media (owner_id);

CREATE INDEX media_sha256_idx ON media (sha256);

CREATE INDEX media_queue_idx
    ON media (available_at)
    WHERE status IN ('pending', 'processing');

CREATE INDEX media_uploading_idx
    ON media (created_at)
    WHERE status = 'uploading';

CREATE INDEX media_failed_idx
    ON media (updated_at)
    WHERE status = 'failed';

CREATE TABLE media_variants (
    media_id UUID NOT NULL REFERENCES media (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    content_type TEXT NOT NULL,
    width INTEGER NOT NULL,
    height INTEGER NOT NULL,
    byte_size BIGINT NOT NULL,
    sha256 BYTEA NOT NULL REFERENCES media_blobs (sha256),
    PRIMARY KEY (media_id, name),
    CONSTRAINT media_variants_name_check CHECK (name IN ('small', 'medium', 'large')),
    CONSTRAINT media_variants_content_type_check
        CHECK (content_type IN ('image/jpeg', 'image/webp')),
    CONSTRAINT media_variants_dimensions_check CHECK (width > 0 AND height > 0),
    CONSTRAINT media_variants_byte_size_check CHECK (byte_size > 0),
    CONSTRAINT media_variants_sha256_check CHECK (octet_length(sha256) = 32)
);

CREATE INDEX media_variants_sha256_idx ON media_variants (sha256);

CREATE TABLE article_revision_media (
    revision_id UUID NOT NULL REFERENCES article_revisions (id),
    media_id UUID NOT NULL REFERENCES media (id),
    PRIMARY KEY (revision_id, media_id)
);

CREATE INDEX article_revision_media_media_id_idx ON article_revision_media (media_id);

CREATE FUNCTION reject_article_revision_media_change() RETURNS trigger
    LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'media references of article revisions are immutable'
        USING ERRCODE = 'restrict_violation';
END;
$$;

CREATE TRIGGER article_revision_media_immutable
    BEFORE UPDATE OR DELETE ON article_revision_media
    FOR EACH ROW EXECUTE FUNCTION reject_article_revision_media_change();

CREATE TRIGGER article_revision_media_no_truncate
    BEFORE TRUNCATE ON article_revision_media
    FOR EACH STATEMENT EXECUTE FUNCTION reject_article_revision_media_change();
