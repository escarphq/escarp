CREATE TABLE article_search_entries (
    article_id UUID PRIMARY KEY,
    revision_id UUID NOT NULL,
    index_version INTEGER NOT NULL,
    title_text TEXT COLLATE "C" NOT NULL,
    title_key TEXT COLLATE "C" NOT NULL,
    title_lexemes TSVECTOR COMPRESSION lz4 NOT NULL,
    lexemes TSVECTOR COMPRESSION lz4 NOT NULL,
    body_text TEXT COMPRESSION lz4 NOT NULL,
    CONSTRAINT article_search_entries_revision_fkey
        FOREIGN KEY (article_id, revision_id)
        REFERENCES article_revisions (article_id, id),
    CONSTRAINT article_search_entries_index_version_check
        CHECK (index_version > 0),
    CONSTRAINT article_search_entries_title_length_check
        CHECK (char_length(title_text) <= 300 AND char_length(title_key) <= 300)
);

CREATE INDEX article_search_entries_title_text_idx
    ON article_search_entries (title_text, article_id);

CREATE INDEX article_search_entries_title_key_idx
    ON article_search_entries (title_key, article_id);

CREATE INDEX article_search_entries_title_lexemes_idx
    ON article_search_entries USING gin (title_lexemes);

CREATE INDEX article_search_entries_lexemes_idx
    ON article_search_entries USING gin (lexemes);
