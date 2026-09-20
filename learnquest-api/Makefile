.DEFAULT_GOAL := help
DATABASE_URL ?= postgres://learnquest:learnquest@localhost:5432/learnquest
export DATABASE_URL

.PHONY: help db-up db-down run build test lint fmt schema seed smoke docker-up

help: ## Show this help
	@grep -E '^[a-zA-Z_-]+:.*?## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-10s\033[0m %s\n", $$1, $$2}'

db-up: ## Start PostgreSQL in Docker
	docker compose up -d --wait db

db-down: ## Stop PostgreSQL (data is kept in a volume)
	docker compose down

run: ## Run the API locally (reads .env; applies migrations on boot)
	cargo run

build: ## Release build
	cargo build --release

test: ## Unit + integration tests (needs PostgreSQL: `make db-up`)
	cargo test

lint: ## Format check + clippy (warnings are errors)
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings

fmt: ## Format code
	cargo fmt

schema: ## Regenerate docs/schema.graphql from the code
	cargo run -q --bin export-schema > docs/schema.graphql

seed: ## Load demo Grade 4 Maths content (50 questions, 5 quizzes)
	docker compose exec -T db psql -U learnquest -d learnquest -v ON_ERROR_STOP=1 < seeds/demo_grade4_math.sql

smoke: ## End-to-end check against a running server (needs curl + jq + seed)
	./scripts/smoke.sh

docker-up: ## Build and run API + PostgreSQL in Docker
	docker compose up --build
