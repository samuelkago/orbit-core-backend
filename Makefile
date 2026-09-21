.DEFAULT_GOAL := help
-include .env
DATABASE_URL ?= postgres://learnquest:learnquest@localhost:5432/learnquest
export DATABASE_URL

.PHONY: help db-check migrate run build test lint fmt schema seed seed-generate demo-users demo-seed smoke

help: ## Show this help
	@grep -E '^[a-zA-Z_-]+:.*?## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-10s\033[0m %s\n", $$1, $$2}'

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

seed: ## Apply migrations and seed curriculum plus demo learners using Rust
	cargo run --bin seed_demo_users

seed-generate: ## Regenerate the deterministic all-grade CBC/CBE SQL seed
	python3 scripts/gen_cbc_curriculum_seed.py > seeds/cbc_all_grades.sql

demo-users: seed ## Alias for the complete Rust demo seed

demo-seed: seed ## Alias for the complete Rust demo seed

smoke: ## End-to-end check against a running server (needs curl + jq + seed)
	./scripts/smoke.sh
