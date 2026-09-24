-- Expand the original free/premium flag into the three Orbit subscription plans.
-- premium_expires_at remains the shared subscription expiry for backwards compatibility.
ALTER TABLE users DROP CONSTRAINT users_account_tier_valid;
ALTER TABLE users ADD CONSTRAINT users_account_tier_valid
    CHECK (account_tier IN ('free', 'quiz', 'quiz_resources', 'premium'));

ALTER TABLE payments DROP CONSTRAINT payments_buyer_identity_valid;
ALTER TABLE payments DROP CONSTRAINT payments_resource_product_valid;
ALTER TABLE payments DROP CONSTRAINT payments_product_type_valid;

ALTER TABLE payments ADD CONSTRAINT payments_product_type_valid CHECK (
    product_type IN ('quiz_subscription', 'quiz_resources_subscription', 'premium_subscription', 'learning_resource')
);
ALTER TABLE payments ADD CONSTRAINT payments_resource_product_valid CHECK (
    (product_type IN ('quiz_subscription', 'quiz_resources_subscription', 'premium_subscription') AND resource_id IS NULL)
    OR (product_type = 'learning_resource' AND resource_id IS NOT NULL)
);
ALTER TABLE payments ADD CONSTRAINT payments_buyer_identity_valid CHECK (
    (product_type IN ('quiz_subscription', 'quiz_resources_subscription', 'premium_subscription') AND user_id IS NOT NULL)
    OR (product_type = 'learning_resource' AND (user_id IS NOT NULL OR buyer_email IS NOT NULL))
);

DROP INDEX idx_users_active_premium;
CREATE INDEX idx_users_active_subscription
    ON users (account_tier, premium_expires_at)
    WHERE account_tier <> 'free';
