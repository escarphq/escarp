-- Verification emails waiting for delivery. Rows are written in the same
-- transaction as the registration or resend request, so requests survive
-- restarts and any instance can deliver them. One row per account collapses
-- repeated requests into one delivery.
CREATE TABLE email_verification_outbox (
    user_id UUID PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    attempts INTEGER NOT NULL DEFAULT 0,
    available_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT email_verification_outbox_attempts_check CHECK (attempts >= 0)
);

CREATE INDEX email_verification_outbox_available_at_idx
    ON email_verification_outbox (available_at);
