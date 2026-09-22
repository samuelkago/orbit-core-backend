CREATE TABLE learning_resources (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    source_title        VARCHAR(180) NOT NULL,
    description         TEXT NOT NULL,
    preview_image_url   TEXT NOT NULL,
    price_amount        BIGINT NOT NULL CHECK (price_amount >= 0),
    currency            VARCHAR(3) NOT NULL DEFAULT 'KES',
    grade_id            UUID NOT NULL REFERENCES grades(id) ON DELETE RESTRICT,
    subject_id          UUID NOT NULL REFERENCES subjects(id) ON DELETE RESTRICT,
    document_object_key TEXT NOT NULL,
    is_published        BOOLEAN NOT NULL DEFAULT FALSE,
    created_by          UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT resource_object_key_not_url CHECK (document_object_key !~* '^https?://')
);

CREATE INDEX idx_learning_resources_catalogue
    ON learning_resources (grade_id, subject_id, is_published, created_at DESC);

CREATE TRIGGER trg_learning_resources_updated_at
    BEFORE UPDATE ON learning_resources
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

ALTER TABLE payments
    ADD COLUMN product_type VARCHAR(30) NOT NULL DEFAULT 'quiz_subscription',
    ADD COLUMN resource_id UUID REFERENCES learning_resources(id) ON DELETE RESTRICT,
    ADD CONSTRAINT payments_product_type_valid CHECK (product_type IN ('quiz_subscription', 'learning_resource')),
    ADD CONSTRAINT payments_resource_product_valid CHECK (
        (product_type = 'quiz_subscription' AND resource_id IS NULL) OR
        (product_type = 'learning_resource' AND resource_id IS NOT NULL)
    );

CREATE TABLE resource_entitlements (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    resource_id UUID NOT NULL REFERENCES learning_resources(id) ON DELETE CASCADE,
    payment_id  UUID REFERENCES payments(id) ON DELETE SET NULL,
    granted_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (user_id, resource_id)
);

CREATE INDEX idx_resource_entitlements_user ON resource_entitlements (user_id, granted_at DESC);
