#!/usr/bin/env bash
# Run the API against a LOCAL PostgreSQL, never the VPS database from .env.
#
#   ./scripts/dev-local.sh                       # API on :7777, emails disabled
#   DEV_ENABLE_EMAIL=1 DEV_ADMIN_EMAIL=you@x.com ./scripts/dev-local.sh   # admin OTP emails via Ferry
#
# Environment variables set here win over .env (dotenvy never overrides existing variables).
set -euo pipefail
cd "$(dirname "$0")/.."

PG_BIN="${PG_BIN:-/opt/homebrew/opt/postgresql@16/bin}"
PGDATA_DIR="${PGDATA_DIR:-../.local-pg}"
PGPORT_LOCAL="${PGPORT_LOCAL:-5433}"

if ! "$PG_BIN/pg_isready" -q -h localhost -p "$PGPORT_LOCAL"; then
  echo "Starting local PostgreSQL on :$PGPORT_LOCAL ..."
  "$PG_BIN/pg_ctl" -D "$PGDATA_DIR" -o "-p $PGPORT_LOCAL -k /tmp" -l "$PGDATA_DIR/server.log" -w start
fi

export DATABASE_URL="postgres://learnquest@localhost:$PGPORT_LOCAL/learnquest"
export BIND_ADDR="${BIND_ADDR:-127.0.0.1:7777}"
export CORS_ALLOWED_ORIGINS="http://localhost:3000,http://localhost:3001"
export WEB_APP_URL="http://localhost:3000"
export ENABLE_PLAYGROUND=true
export ENABLE_INTROSPECTION=true
export BOOTSTRAP_ADMIN_EMAIL="${DEV_ADMIN_EMAIL:-admin@orbit.local}"
export BOOTSTRAP_ADMIN_PASSWORD="${DEV_ADMIN_PASSWORD:-orbit-local-admin-1}"
export PAYSTACK_SECRET_KEY=""

# Shared with orbit-forge/.env (FORGE_SERVICE_KEY); read it from there if not already exported.
if [[ -z "${FORGE_SERVICE_KEY:-}" && -f ../orbit-forge/.env ]]; then
  FORGE_SERVICE_KEY="$(grep -E '^FORGE_SERVICE_KEY=' ../orbit-forge/.env | cut -d= -f2-)"
  export FORGE_SERVICE_KEY
fi
export FORGE_COACH_URL="${FORGE_COACH_URL:-http://127.0.0.1:8090}"

if [[ "${DEV_ENABLE_EMAIL:-0}" != "1" ]]; then
  export FERRY_API_BASE_URL="" FERRY_API_KEY=""
fi

exec cargo run --bin learnquest-api
