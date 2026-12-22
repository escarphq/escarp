CREATE TABLE article_previews (
    article_id UUID PRIMARY KEY REFERENCES articles (id) ON DELETE CASCADE,
    revision_id UUID NOT NULL,
    search_version BIGINT NOT NULL,
    excerpt TEXT,
    excerpt_truncated BOOLEAN NOT NULL,
    image_media_id UUID,
    image_alt TEXT,
    image_crop JSONB,
    image_fit TEXT,
    CONSTRAINT article_previews_revision_fkey FOREIGN KEY (article_id, revision_id)
        REFERENCES article_revisions (article_id, id),
    CONSTRAINT article_previews_excerpt_check
        CHECK (excerpt IS NULL OR char_length(excerpt) BETWEEN 1 AND 2000),
    CONSTRAINT article_previews_truncation_check
        CHECK (excerpt IS NOT NULL OR NOT excerpt_truncated),
    CONSTRAINT article_previews_image_check
        CHECK ((image_media_id IS NULL) = (image_alt IS NULL)),
    CONSTRAINT article_previews_image_details_check
        CHECK (image_media_id IS NOT NULL OR (image_crop IS NULL AND image_fit IS NULL)),
    CONSTRAINT article_previews_crop_check
        CHECK (image_crop IS NULL OR jsonb_typeof(image_crop) = 'object'),
    CONSTRAINT article_previews_fit_check
        CHECK (image_fit IS NULL OR image_fit = 'contain')
);

CREATE FUNCTION carry_article_preview_forward() RETURNS trigger
    LANGUAGE plpgsql
AS $$
BEGIN
    UPDATE article_previews
    SET search_version = NEW.search_version
    WHERE article_id = NEW.id
        AND revision_id = NEW.head_revision_id
        AND search_version = OLD.search_version;
    RETURN NULL;
END;
$$;

CREATE TRIGGER articles_preview_language_change
    AFTER UPDATE ON articles
    FOR EACH ROW
    WHEN (
        OLD.language IS DISTINCT FROM NEW.language
        AND OLD.head_revision_id IS NOT DISTINCT FROM NEW.head_revision_id
        AND OLD.search_version IS DISTINCT FROM NEW.search_version
    )
    EXECUTE FUNCTION carry_article_preview_forward();
