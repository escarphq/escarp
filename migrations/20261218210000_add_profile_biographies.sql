ALTER TABLE profiles
    ADD COLUMN biography TEXT NOT NULL DEFAULT '',
    ADD CONSTRAINT profiles_biography_length_check CHECK (char_length(biography) <= 2000);
