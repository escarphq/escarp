ALTER TABLE profiles
    ADD COLUMN version BIGINT NOT NULL DEFAULT 1,
    ADD COLUMN avatar_media_id UUID,
    ADD CONSTRAINT profiles_version_check CHECK (version > 0),
    ADD CONSTRAINT profiles_avatar_media_fkey
        FOREIGN KEY (avatar_media_id) REFERENCES media (id);

CREATE INDEX profiles_avatar_media_id_idx
    ON profiles (avatar_media_id)
    WHERE avatar_media_id IS NOT NULL;
