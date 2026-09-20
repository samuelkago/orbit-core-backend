-- 0001: shared helpers, users, roles
-- gen_random_uuid() is built into PostgreSQL 13+, no extension required.

CREATE OR REPLACE FUNCTION set_updated_at() RETURNS trigger AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TABLE users (
    id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),

    -- Emails/usernames are normalised to lower-case by the application;
    -- the CHECKs make the database enforce it too.
    email             VARCHAR(255) NOT NULL UNIQUE,
    username          VARCHAR(100) UNIQUE,

    password_hash     TEXT NOT NULL,

    first_name        VARCHAR(100),
    last_name         VARCHAR(100),
    display_name      VARCHAR(200),

    status            VARCHAR(30) NOT NULL DEFAULT 'active',
    email_verified_at TIMESTAMPTZ,
    last_login_at     TIMESTAMPTZ,

    total_xp          BIGINT NOT NULL DEFAULT 0,
    current_level     INT NOT NULL DEFAULT 1,

    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT users_email_lowercase CHECK (email = lower(email)),
    CONSTRAINT users_username_lowercase CHECK (username IS NULL OR username = lower(username)),
    CONSTRAINT users_status_valid CHECK (status IN ('active', 'suspended', 'deleted')),
    CONSTRAINT users_xp_non_negative CHECK (total_xp >= 0),
    CONSTRAINT users_level_positive CHECK (current_level >= 1)
);

CREATE TRIGGER trg_users_updated_at
    BEFORE UPDATE ON users
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE roles (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name       VARCHAR(50) NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE user_roles (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role_id UUID NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    PRIMARY KEY (user_id, role_id)
);

CREATE INDEX idx_user_roles_role ON user_roles (role_id);

-- Structural reference data: the application depends on these two roles existing.
INSERT INTO roles (name) VALUES ('learner'), ('admin');
