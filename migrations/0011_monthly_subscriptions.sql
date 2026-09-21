-- Premium access is a renewable monthly entitlement. Existing premium users
-- receive one month from the migration date so no paid account is cut off.
ALTER TABLE users ADD COLUMN premium_expires_at TIMESTAMPTZ;

UPDATE users
SET premium_expires_at = NOW() + INTERVAL '1 month'
WHERE account_tier = 'premium' AND premium_expires_at IS NULL;

ALTER TABLE payments
    ADD COLUMN subscription_starts_at TIMESTAMPTZ,
    ADD COLUMN subscription_ends_at TIMESTAMPTZ;

UPDATE payments
SET subscription_starts_at = COALESCE(paid_at, created_at),
    subscription_ends_at = COALESCE(paid_at, created_at) + INTERVAL '1 month'
WHERE status = 'success' AND subscription_ends_at IS NULL;

CREATE INDEX idx_users_active_premium
    ON users (premium_expires_at)
    WHERE account_tier = 'premium';
