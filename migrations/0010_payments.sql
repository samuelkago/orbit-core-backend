CREATE TABLE payments (
    id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id           UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider          VARCHAR(30) NOT NULL DEFAULT 'paystack',
    reference         VARCHAR(120) NOT NULL UNIQUE,
    amount            BIGINT NOT NULL CHECK (amount > 0),
    currency          VARCHAR(3) NOT NULL,
    status            VARCHAR(30) NOT NULL DEFAULT 'initialized',
    access_code       VARCHAR(255),
    provider_response JSONB,
    paid_at           TIMESTAMPTZ,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT payments_status_valid CHECK (status IN ('initialized', 'pending', 'success', 'failed', 'abandoned'))
);

CREATE INDEX idx_payments_user_created ON payments (user_id, created_at DESC);

CREATE TRIGGER trg_payments_updated_at
    BEFORE UPDATE ON payments
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
