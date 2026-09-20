-- Subscription entitlement is owned by the API. Payment providers may update this
-- field later; the learning domain only needs a stable free/premium distinction.
ALTER TABLE users
    ADD COLUMN account_tier VARCHAR(20) NOT NULL DEFAULT 'free',
    ADD CONSTRAINT users_account_tier_valid CHECK (account_tier IN ('free', 'premium'));

