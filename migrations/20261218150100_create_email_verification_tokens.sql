-- Tokens are bound to one email row. Reclaiming an account deletes the row
-- and its tokens, so a token can never confirm a later account. Only a hash
-- of each token is stored.
CREATE TABLE email_verification_tokens (
    token_hash BYTEA PRIMARY KEY,
    user_email_id UUID NOT NULL REFERENCES user_emails (id) ON DELETE CASCADE,
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT email_verification_tokens_token_hash_length_check
        CHECK (octet_length(token_hash) = 32)
);

CREATE INDEX email_verification_tokens_user_email_id_idx
    ON email_verification_tokens (user_email_id);
