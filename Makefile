.DEFAULT_GOAL := help
-include .env
DATABASE_URL ?= postgres://learnquest:learnquest@localhost:5432/learnquest
export DATABASE_URL

MAKEFILE_PATH := $(abspath $(firstword $(MAKEFILE_LIST)))
REPO_ROOT := $(abspath $(dir $(MAKEFILE_PATH))/..)
PRODUCTION_ENV := $(REPO_ROOT)/.env.production
PRODUCTION_COMPOSE := $(REPO_ROOT)/compose.api.production.yaml

.PHONY: help db-check migrate run build test lint fmt schema seed seed-generate quiz-validate demo-users demo-seed smoke deploy logs

help: ## Show this help
	@grep -E '^[a-zA-Z_-]+:.*?## ' "$(MAKEFILE_PATH)" | awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-10s\033[0m %s\n", $$1, $$2}'

db-check: ## Verify the local PostgreSQL database is reachable
	pg_isready -d "$(DATABASE_URL)"

migrate: ## Apply embedded migrations without installing sqlx-cli
	cargo run --bin migrate

run: ## Run the API locally (reads .env; applies migrations on boot)
	cargo run

build: ## Release build
	cargo build --release

test: ## Unit + integration tests (needs local PostgreSQL)
	cargo test

lint: ## Format check + clippy (warnings are errors)
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings

fmt: ## Format code
	cargo fmt

schema: ## Regenerate docs/schema.graphql from the code
	cargo run -q --bin export-schema > docs/schema.graphql

seed: ## Apply migrations and seed demo learners using Rust
	cargo run --bin seed_demo_users

seed-generate: ## Regenerate the deterministic all-grade CBC/CBE SQL seed
	python3 scripts/gen_cbc_curriculum_seed.py > seeds/cbc_all_grades.sql

quiz-validate: ## Validate the Grade 1 KICD-aligned quiz JSON
	python3 scripts/validate_quiz_json.py content/quizzes/grade-1-kicd.json

demo-users: seed ## Alias for the complete Rust demo seed

demo-seed: seed ## Alias for the complete Rust demo seed

smoke: ## End-to-end check against a running server (needs curl + jq + seed)
	./scripts/smoke.sh

deploy: ## Build and start the production API container
	docker compose --env-file "$(PRODUCTION_ENV)" -f "$(PRODUCTION_COMPOSE)" up -d --build

logs: ## Follow the production API container logs (Ctrl+C to stop)
	docker compose --env-file "$(PRODUCTION_ENV)" -f "$(PRODUCTION_COMPOSE)" logs --follow --tail=200 api
