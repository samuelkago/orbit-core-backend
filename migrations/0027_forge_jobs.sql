-- Work queue and health reporting for the orbit-forge AI service.
--
-- The forge worker never accepts inbound connections: it polls the API (outbound only),
-- claims queued jobs, reports progress, and pushes a heartbeat with its metrics.
-- Admins queue jobs and watch them from the admin panel.

CREATE TABLE forge_jobs (
    id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    kind             VARCHAR(20) NOT NULL,
    params           JSONB NOT NULL DEFAULT '{}'::jsonb,
    status           VARCHAR(20) NOT NULL DEFAULT 'queued',
    cancel_requested BOOLEAN NOT NULL DEFAULT FALSE,
    progress_done    INTEGER NOT NULL DEFAULT 0,
    progress_total   INTEGER NOT NULL DEFAULT 0,
    message          TEXT,
    result           JSONB,
    error            TEXT,
    requested_by     UUID REFERENCES users(id) ON DELETE SET NULL,
    worker_id        TEXT,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    started_at       TIMESTAMPTZ,
    finished_at      TIMESTAMPTZ,
    heartbeat_at     TIMESTAMPTZ,
    CONSTRAINT forge_jobs_kind_valid CHECK (kind IN ('generate', 'ingest')),
    CONSTRAINT forge_jobs_status_valid CHECK (status IN ('queued', 'running', 'succeeded', 'failed', 'cancelled'))
);

CREATE INDEX idx_forge_jobs_queue ON forge_jobs (status, created_at);
CREATE INDEX idx_forge_jobs_recent ON forge_jobs (created_at DESC);

-- A single row: the latest heartbeat from the (single) worker.
CREATE TABLE forge_worker (
    id           SMALLINT PRIMARY KEY DEFAULT 1,
    worker_id    TEXT NOT NULL,
    version      TEXT,
    metrics      JSONB NOT NULL DEFAULT '{}'::jsonb,
    started_at   TIMESTAMPTZ,
    heartbeat_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT forge_worker_single_row CHECK (id = 1)
);
