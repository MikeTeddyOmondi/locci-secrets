# 🔐 Locci Secrets

Secrets management for indie developers. Manage environment
variables, API keys, and certificates — and inject them into services at
runtime without `.env` files or `dotenv` packages.

```
┌────────────────────────────────────────────────────────┐
│                    locci-secrets serve                 │
│                                                        │
│  POST /api/v1/projects/{id}/secrets  → store secret    │
│  GET  /api/v1/inject?env=production  → runtime bundle  │
└────────────────────────────────────────────────────────┘
        ↑ your services call this at startup
        no .env files needed
```

## Features

- **AES-256-GCM** encryption at rest for every secret value
- **Argon2id** hashed API tokens — raw value shown once
- **Runtime injection** — services pull secrets at startup via HTTP, zero
  `.env` files or `dotenv` packages needed
- **Multi-environment** — `production`, `staging`, `development` per project
- **Web UI** — optional, toggle with `--web` flag (served by the same Axum binary)
- **Dual-database** — SQLite for local/test, Postgres for staging/prod —
  same codebase, zero refactor (enum dispatch pattern)
- **CLI** — manage everything from the terminal
- **Rust + TypeScript SDKs** for runtime secret injection in your services

## Workspace layout

```
locci-secrets/
├── crates/
│   ├── core/         # models, traits, errors — no heavy deps
│   ├── db/           # SQLx repos + enum_dispatch (Postgres)
│   ├── http/         # Axum server, routes, AES crypto
│   └── cli/          # locci-secrets binary (Clap derive)
├── sdk/
│   ├── rust/         # locci-secrets-sdk crate
│   └── ts/           # @locci/secrets npm package (tsdown)
├── web/              # static HTML/CSS/JS UI
└── migrations/       # SQL schema files
```

## Quick start

### 1. Build

```bash
cargo build --release -p locci-secrets
```

### 2. Start with Postgres (staging/prod)

```bash
  LOCCI_SECRETS_MASTER_KEY="change-me-32-chars-minimum!!!" \
  LOCCI_SECRETS_DATABASE_URL="postgres://user:pass@localhost/locci_secrets" \
  --web \
  --web-dir ./web \
  ./target/release/locci-secrets serve --web --bind 0.0.0.0:4000
```

### 3. Create a project and add a secret (CLI)

```bash
# Create project
locci-secrets project create \
  --server http://localhost:4000 \
  --token $LOCCI_SECRETS_TOKEN \
  --name "my-api"

# Set a secret
locci-secrets secret set \
  --server http://localhost:4000 \
  --token $LOCCI_SECRETS_TOKEN \
  --project <project-id> \
  --env production \
  DATABASE_URL "postgres://user:pass@db/mydb"
```

### 4. Runtime injection — no .env files

```bash
# Exec your service with secrets pre-loaded into its environment
locci-secrets run \
  --token $LOCCI_SECRETS_TOKEN \
  --project <project-id> \
  --env production \
  -- node server.js
```

```bash
# Or export as shell vars (e.g. in a Dockerfile entrypoint)
eval "$(locci-secrets secret export --project <id> --env production)"
```

## Environment variables

All flags can be set via env vars prefixed with `LOCCI_SECRETS_`:

| Variable                     | Default                                        | Description                   |
| ---------------------------- | ---------------------------------------------- | ----------------------------- |
| `LOCCI_SECRETS_DATABASE_URL` | `postgres://user:pass@localhost/locci_secrets` | Database connection string    |
| `LOCCI_SECRETS_MASTER_KEY`   | _(required)_                                   | AES-256 master encryption key |
| `LOCCI_SECRETS_BIND`         | `0.0.0.0:4000`                                 | Listen address                |
| `LOCCI_SECRETS_WEB_DIR`      | `./web`                                        | Static web UI directory       |
| `LOCCI_SECRETS_SERVER_URL`   | `http://localhost:4000`                        | Server URL (client commands)  |
| `LOCCI_SECRETS_TOKEN`        | _(empty)_                                      | API token (client commands)   |
| `LOCCI_SECRETS_LOG`          | `info`                                         | Log level filter              |
| `LOCCI_SECRETS_PROJECT`      | _(empty)_                                      | Default project ID for `run`  |

## Rust SDK

```toml
# Cargo.toml
locci-secrets-sdk = { path = "./sdk/rust" }
```

```rust
use locci_secrets_sdk::LocciSecrets;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let client = LocciSecrets::new(
        std::env::var("LOCCI_SECRETS_TOKEN")?,
        "https://secrets.locci.cloud",
    );

    // Fetch production secrets and set them as process env vars
    let count = client.inject_to_env("production").await?;
    println!("injected {count} secrets");

    // Now works normally — no dotenv needed
    let db = std::env::var("DATABASE_URL")?;
    Ok(())
}
```

## TypeScript SDK

```bash
cd sdk/ts && npm install && npm run build
```

```ts
import { LocciSecrets } from "@locci/secrets";

const client = new LocciSecrets({
  token: process.env.LOCCI_SECRETS_TOKEN!,
  apiUrl: "https://secrets.locci.cloud",
});

// Inject into process.env at startup
await client.injectToEnv("production");

// No dotenv, no .env file — works everywhere
console.log(process.env.DATABASE_URL);
```

## Web UI

Pass `--web` to `serve` to enable the bundled web interface:

```bash
locci-secrets serve --web --web-dir ./web
# Open http://localhost:4000
```

Features: project management, secret CRUD per environment, API token creation
with one-time raw token display, copy-to-clipboard, environment switcher.

## REST API

All endpoints require `Authorization: Bearer <token>`.

```
GET    /api/v1/projects
POST   /api/v1/projects
DELETE /api/v1/projects/:id

GET    /api/v1/projects/:id/secrets?env=production
POST   /api/v1/projects/:id/secrets
PUT    /api/v1/projects/:id/secrets/:sid
DELETE /api/v1/projects/:id/secrets/:sid

GET    /api/v1/projects/:id/tokens
POST   /api/v1/projects/:id/tokens
DELETE /api/v1/projects/:id/tokens/:tid

GET    /api/v1/inject?env=production   ← runtime injection endpoint
```

## Architecture notes

### Enum dispatch (SQLite ↔ Postgres)

The `db` crate uses the [`enum_dispatch`](https://docs.rs/enum_dispatch) crate
so handlers never see a vtable. Switch databases by changing the `DATABASE_URL`
prefix — all dispatch is static match arms generated at compile time.

See `NOTES-enum-dispatch.md` for a focused example with rusqlite + Axum.

### Encryption

Secrets are encrypted with AES-256-GCM before storage. The `master_key` is
used to derive a 32-byte key; each secret gets a fresh random 96-bit nonce
stored alongside the ciphertext. The nonce and ciphertext are base64-encoded
together in one column.

**Back up your master key.** Losing it means losing all secrets.

## License

Apache 2.0 — see [LICENSE](./LICENSE).
