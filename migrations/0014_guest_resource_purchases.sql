ALTER TABLE payments ADD COLUMN buyer_email TEXT;
ALTER TABLE payments ALTER COLUMN user_id DROP NOT NULL;

ALTER TABLE payments ADD CONSTRAINT payments_buyer_identity_valid CHECK (
    (product_type = 'quiz_subscription' AND user_id IS NOT NULL)
    OR
    (product_type = 'learning_resource' AND (user_id IS NOT NULL OR buyer_email IS NOT NULL))
);

CREATE INDEX idx_payments_buyer_email_created ON payments (lower(buyer_email), created_at DESC)
WHERE buyer_email IS NOT NULL;

