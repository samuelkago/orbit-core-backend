CREATE TABLE admin_otp_challenges (
    id          UUID PRIMARY KEY,
    user_id     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    code_hash   TEXT NOT NULL,
    expires_at  TIMESTAMPTZ NOT NULL,
    attempts    SMALLINT NOT NULL DEFAULT 0,
    consumed_at TIMESTAMPTZ,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_admin_otp_user_created
    ON admin_otp_challenges (user_id, created_at DESC);

CREATE INDEX idx_admin_otp_expiry
    ON admin_otp_challenges (expires_at)
    WHERE consumed_at IS NULL;
