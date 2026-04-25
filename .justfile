# locci-secrets justfile
# Usage: just <recipe>

set dotenv-load := true

db_url  := env_var_or_default("LOCCI_SECRETS_DATABASE_URL", "postgres://locci:locci_dev_password@localhost:5432/locci_secrets")
bind    := env_var_or_default("LOCCI_SECRETS_BIND", "0.0.0.0:4000")
server  := env_var_or_default("LOCCI_SECRETS_SERVER_URL", "http://localhost:4000")
web_dir := env_var_or_default("LOCCI_SECRETS_WEB_DIR", "./web")
log     := env_var_or_default("LOCCI_SECRETS_LOG", "info")

# ── Default: list all recipes ─────────────────────────────────────────────────
default:
    @just --list

# ── Build ─────────────────────────────────────────────────────────────────────

# Build all crates (debug)
build:
    cargo build

# Build release binary
build-release:
    cargo build --release -p locci-secrets

# Build only the CLI binary (debug)
build-cli:
    cargo build -p locci-secrets

# Build the TypeScript SDK
build-ts:
    cd sdk/ts && npm install && npm run build

# Build everything including TS SDK
build-all: build-release build-ts

# ── Run ───────────────────────────────────────────────────────────────────────

# Start server (no web UI)
serve:
    LOCCI_SECRETS_LOG={{log}} cargo run -p locci-secrets -- serve \
        --database-url {{db_url}} \
        --bind {{bind}}

# Start server with web UI enabled
serve-web:
    LOCCI_SECRETS_LOG={{log}} cargo run -p locci-secrets -- serve \
        --database-url {{db_url}} \
        --bind {{bind}} \
        --web \
        --web-dir {{web_dir}}

# Start with debug logging + web UI
serve-debug:
    LOCCI_SECRETS_LOG=debug cargo run -p locci-secrets -- serve \
        --database-url {{db_url}} \
        --bind {{bind}} \
        --web \
        --web-dir {{web_dir}}

# ── Dev ───────────────────────────────────────────────────────────────────────

# Watch and rebuild (requires cargo-watch)
watch:
    cargo watch -x 'run -p locci-secrets -- serve --database-url {{db_url}} --bind {{bind}} --web --web-dir {{web_dir}}'

# Watch TS SDK
watch-ts:
    cd sdk/ts && npm run dev

# ── Test ──────────────────────────────────────────────────────────────────────

# Run all tests
test:
    cargo test

# Run tests with output
test-verbose:
    cargo test -- --nocapture

# Run a specific test by name
test-one name:
    cargo test {{name}} -- --nocapture

# ── Lint / Format ─────────────────────────────────────────────────────────────

# Format all Rust code
fmt:
    cargo fmt --all

# Lint with clippy
lint:
    cargo clippy --all-targets --all-features -- -D warnings

# Format + lint
check: fmt lint

# Type-check TS SDK
check-ts:
    cd sdk/ts && npm run check

# ── Database ──────────────────────────────────────────────────────────────────

# Run Postgres migrations
migrate:
    docker compose exec -T postgres psql -U locci -d locci_secrets < migrations/001_init.pg.sql
    @echo "Migrations applied"

# Run a specific migration file: just migrate-file migrations/002_token_lookup_key.pg.sql
migrate-file file:
    docker compose exec -T postgres psql -U locci -d locci_secrets < {{file}}
    @echo "Applied {{file}}"

# Generate .sqlx offline query cache (run once, then commit .sqlx/)
sqlx-prepare:
    DATABASE_URL={{db_url}} cargo sqlx prepare --workspace

# Verify offline cache matches current queries
sqlx-check:
    DATABASE_URL={{db_url}} cargo sqlx prepare --workspace --check

# ── Docker Compose ────────────────────────────────────────────────────────────

# Start Postgres in the background
db-up:
    docker compose up -d

# Stop Postgres
db-down:
    docker compose down

# Stop and wipe volume (full reset)
db-nuke:
    docker compose down -v

# Tail Postgres logs
db-logs:
    docker compose logs -f postgres

# Connect to Postgres via psql inside the container
db-psql:
    docker compose exec postgres psql -U locci -d locci_secrets

# ── CLI shortcuts (require server running + LOCCI_SECRETS_TOKEN set) ──────────

# List all projects
projects:
    cargo run -p locci-secrets -- project list \
        --server {{server}} \
        --token "$LOCCI_SECRETS_TOKEN"

# Create a project: just new-project name="my-api"
new-project name description="":
    cargo run -p locci-secrets -- project create \
        --server {{server}} \
        --token "$LOCCI_SECRETS_TOKEN" \
        --name "{{name}}" \
        {{ if description != "" { '--description "' + description + '"' } else { "" } }}

# List secrets: just secrets project=<id> env=production
secrets project env="production":
    cargo run -p locci-secrets -- secret list \
        --server {{server}} \
        --token "$LOCCI_SECRETS_TOKEN" \
        --project {{project}} \
        --env {{env}}

# Set a secret: just set project=<id> key=DATABASE_URL value="postgres://..."
set project key value env="production":
    cargo run -p locci-secrets -- secret set \
        --server {{server}} \
        --token "$LOCCI_SECRETS_TOKEN" \
        --project {{project}} \
        --env {{env}} \
        {{key}} "{{value}}"

# Export secrets as shell vars: eval "$(just export project=<id>)"
export project env="production":
    cargo run -p locci-secrets -- secret export \
        --server {{server}} \
        --token "$LOCCI_SECRETS_TOKEN" \
        --project {{project}} \
        --env {{env}}

# Create an API token: just new-token project=<id> name=ci-pipeline
new-token project name env="production":
    cargo run -p locci-secrets -- token create \
        --server {{server}} \
        --token "$LOCCI_SECRETS_TOKEN" \
        --project {{project}} \
        --name {{name}} \
        --env {{env}}

# ── Release ───────────────────────────────────────────────────────────────────

# Full release build + package tarball
package:
    cargo build --release -p locci-secrets
    cd sdk/ts && npm install && npm run build
    tar czf locci-secrets-$(git describe --tags --always).tar.gz \
        -C target/release locci-secrets \
        --exclude '*.tar.gz'
    @echo "Packaged locci-secrets-$(git describe --tags --always).tar.gz"

# Print binary size
binary-size:
    @ls -lh target/release/locci-secrets 2>/dev/null || echo "Run 'just build-release' first"

# ── Misc ──────────────────────────────────────────────────────────────────────

# Show all active env vars
env:
    @echo "LOCCI_SECRETS_DATABASE_URL = {{db_url}}"
    @echo "LOCCI_SECRETS_BIND         = {{bind}}"
    @echo "LOCCI_SECRETS_SERVER_URL   = {{server}}"
    @echo "LOCCI_SECRETS_WEB_DIR      = {{web_dir}}"
    @echo "LOCCI_SECRETS_LOG          = {{log}}"
    @echo "LOCCI_SECRETS_MASTER_KEY   = (from env)"
    @echo "LOCCI_SECRETS_TOKEN        = (from env)"

# Install cargo dev tools
install-tools:
    cargo install cargo-watch
    cargo install sqlx-cli --no-default-features --features postgres
    
# ── Rust SDK Examples ───────────────────────────────────────────────────────────

# [Rust example] inject secrets into process env
rs-example-inject:
    LOCCI_SECRETS_TOKEN=$LOCCI_SECRETS_TOKEN cargo run --example inject -p locci-secrets-sdk

# [Rust example] full CRUD walkthrough
rs-example-manage:
    LOCCI_SECRETS_TOKEN=$LOCCI_SECRETS_TOKEN cargo run --example manage -p locci-secrets-sdk

# [Rust example] fetch without injecting to env
rs-example-bundle:
    LOCCI_SECRETS_TOKEN=$LOCCI_SECRETS_TOKEN cargo run --example bundle -p locci-secrets-sdk

# ── TypeScript SDK examples ───────────────────────────────────────────────────

# [Typescript example] inject
ts-example-inject:
    cd sdk/ts && LOCCI_SECRETS_TOKEN=$LOCCI_SECRETS_TOKEN npm run example:inject

# [Typescript example] bundle without env injection
ts-example-bundle:
    cd sdk/ts && LOCCI_SECRETS_TOKEN=$LOCCI_SECRETS_TOKEN npm run example:bundle

# [Typescript example] full CRUD
ts-example-manage:
    cd sdk/ts && LOCCI_SECRETS_TOKEN=$LOCCI_SECRETS_TOKEN npm run example:manage

# [Typescript example] real service bootstrap pattern
ts-example-service:
    cd sdk/ts && LOCCI_SECRETS_TOKEN=$LOCCI_SECRETS_TOKEN npm run example:service

    