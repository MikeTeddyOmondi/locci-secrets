# Locci Secrets — Production Readiness Refactor Phases

A phased plan for hardening Locci Secrets from its current "better than .env"
state to a production-grade secrets platform. Each phase is self-contained and
additive — no phase breaks the current API or requires re-architecture of the
next.

**Current state (as of this document):**

- Single Postgres backend, sqlx offline mode
- AES-256-GCM encryption with HKDF-SHA256 key derivation
- Argon2id token hashing with lookup_key prefix for O(1) auth
- Auth middleware on all CRUD routes (`require_auth`)
- Static lsk\_ tokens, no expiry enforcement in practice
- Web UI served by Axum behind `--web` flag
- Rust + TypeScript SDKs with examples

---

## Phase 1 — Stability & correctness (no new features)

**Goal:** make the existing code production-correct before adding anything new.
All changes are internal — no API surface changes, no migration required.

### 1.1 Token expiry enforcement

**Problem:** `expires_at` is stored but the inject endpoint checks it; the auth
middleware (`require_auth`) does not.

**Fix:** add expiry check to `crates/http/src/auth.rs`:

```rust
// in verify()
if let Some(exp) = token.expires_at {
    if exp < chrono::Utc::now() {
        return Err("token has expired".into());
    }
}
```

This is a one-line addition after the argon2 verify block. Test by creating a
token with `expires_at` 1 minute in the past and confirming 401 on CRUD routes.

### 1.2 Replace `unwrap_or_default()` on UUID parsing in sqlite (removed, but document)

The sqlite backend was removed. Confirm `postgres.rs` never calls
`Uuid::parse_str` — it receives `Uuid` directly from sqlx. ✓ Already clean.

### 1.3 Input validation

**Problem:** no validation on secret `key` format, project `name` length, or
environment string content. A key of `""` or `"../../etc"` is accepted.

**Add to `crates/core/src/models.rs`:**

```rust
impl CreateSecret {
    pub fn validate(&self) -> locci_secrets_core::error::Result<()> {
        if self.key.is_empty() {
            return Err(SecretsError::Validation("key cannot be empty".into()));
        }
        if self.key.len() > 256 {
            return Err(SecretsError::Validation("key too long (max 256)".into()));
        }
        // env var naming: alphanumeric + underscore only
        if !self.key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(SecretsError::Validation(
                "key must contain only ASCII letters, digits, and underscores".into()
            ));
        }
        if self.environment.is_empty() {
            return Err(SecretsError::Validation("environment cannot be empty".into()));
        }
        Ok(())
    }
}
```

Call `input.validate()?` at the top of `PgSecretRepository::create`.

**No migration needed.** No API surface change — invalid inputs get 400 instead
of being silently stored.

### 1.4 Structured error logging

**Problem:** `tracing::warn!` on decrypt failure loses context for debugging.

**Fix in `crates/http/src/routes/secrets.rs`:**

```rust
// replace
.unwrap_or_else(|_| "[decryption failed]".into())

// with
.unwrap_or_else(|e| {
    tracing::error!(secret_id = %secret.id, error = %e, "decryption failed");
    "[decryption failed]".into()
})
```

### 1.5 Graceful shutdown

**Problem:** `axum::serve` runs until the process is killed. No cleanup.

**Fix in `crates/http/src/lib.rs`:**

```rust
use tokio::signal;

pub async fn serve(repos: Repos, cfg: ServerConfig) -> anyhow::Result<()> {
    let app      = build_router(repos, &cfg).await;
    let listener = tokio::net::TcpListener::bind(&cfg.bind).await?;
    tracing::info!("listening on http://{}", cfg.bind);

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c().await.expect("failed to install Ctrl+C handler");
    };
    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutdown signal received");
}
```

**Migration:** none. **API change:** none.

### 1.6 Health check endpoint

Add `GET /health` returning `{"status": "ok", "version": "0.1.0"}` — excluded
from auth middleware. Required for Docker/k8s liveness probes.

```rust
// crates/http/src/routes/health.rs
use axum::{routing::get, Json, Router};
use crate::state::SharedState;

pub fn router() -> Router<SharedState> {
    Router::new().route("/health", get(handler))
}

async fn handler() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status":  "ok",
        "version": env!("CARGO_PKG_VERSION"),
    }))
}
```

Wire into `lib.rs` alongside `inject` (outside auth middleware).

---

## Phase 2 — Short-lived tokens & token lifecycle

**Goal:** eliminate indefinite static tokens. A leaked token expires
automatically. This is the most impactful security improvement possible without
architectural changes.

**Migration required:** `003_token_ttl.pg.sql`

### 2.1 Default token TTL

Add `default_ttl_hours` column to `api_tokens` (nullable — NULL means no
expiry, preserved for backward compat with existing tokens):

```sql
-- migrations/003_token_ttl.pg.sql
ALTER TABLE api_tokens ADD COLUMN IF NOT EXISTS default_ttl_hours INTEGER;
```

**No code change yet.** Existing tokens continue to work.

### 2.2 Token creation with TTL

Update `CreateApiToken` in `crates/core/src/models.rs`:

```rust
pub struct CreateApiToken {
    pub project_id:  Uuid,
    pub name:        String,
    pub environment: String,
    pub expires_at:  Option<DateTime<Utc>>,  // already present
    pub ttl_hours:   Option<i32>,             // NEW — auto-sets expires_at
}
```

In `PgApiTokenRepository::create`, resolve `expires_at`:

```rust
let expires_at = input.expires_at.or_else(|| {
    input.ttl_hours.map(|h| Utc::now() + chrono::Duration::hours(h as i64))
});
```

### 2.3 Token renewal endpoint

```
POST /api/v1/tokens/:id/renew
Authorization: Bearer <current valid token>
Body: { "ttl_hours": 24 }
Response: { "expires_at": "2026-05-10T..." }
```

Services renew their own token before expiry — no human intervention needed.
Only the token itself can renew itself (verified by `require_auth`).

### 2.4 CLI token management

```bash
# create with 24h TTL
locci-secrets token create --project <id> --name ci --env production --ttl 24

# renew (call from within the service)
locci-secrets token renew --id <token-id> --ttl 24
```

### 2.5 SDK auto-renewal

Add to `LocciSecrets` (Rust SDK) and `LocciSecrets` (TS SDK):

```rust
// Rust SDK
pub async fn inject_with_renewal(
    &self,
    environment: &str,
    renew_threshold_hours: u64,   // renew if expiry < this many hours away
) -> Result<SecretBundle> { ... }
```

---

## Phase 3 — Per-project key derivation

**Goal:** contain the blast radius of a master key leak. A compromised
per-project key only exposes that project's secrets.

**Migration required:** `004_secret_key_version.pg.sql`

### 3.1 Add `key_version` and `project_key_salt` columns

```sql
-- migrations/004_secret_key_version.pg.sql
ALTER TABLE secrets ADD COLUMN IF NOT EXISTS key_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE projects ADD COLUMN IF NOT EXISTS key_salt TEXT;

-- generate a random salt for existing projects
UPDATE projects SET key_salt = encode(gen_random_bytes(32), 'hex') WHERE key_salt IS NULL;

ALTER TABLE projects ALTER COLUMN key_salt SET NOT NULL;
```

### 3.2 Per-project key derivation in `crypto.rs`

```rust
// HKDF-SHA256 key derivation introduced 2026-04-22.
// Per-project derivation added in Phase 3.
// info = "locci-secrets-v1:<project_id>:<key_salt>"

pub fn derive_project_key(
    master_key: &str,
    project_id: Uuid,
    key_salt:   &str,
) -> [u8; 32] {
    use hkdf::Hkdf;
    use sha2::Sha256;
    let hk = Hkdf::<Sha256>::new(None, master_key.as_bytes());
    let mut key = [0u8; 32];
    let info = format!("locci-secrets-v1:{}:{}", project_id, key_salt);
    hk.expand(info.as_bytes(), &mut key).expect("HKDF expand failed");
    key
}
```

### 3.3 Update encrypt/decrypt signatures

```rust
pub fn encrypt(plaintext: &str, master_key: &str, project_id: Uuid, salt: &str) -> Result<String>
pub fn decrypt(encoded: &str, master_key: &str, project_id: Uuid, salt: &str) -> Result<String>
```

This is a breaking internal change. All route handlers that call `encrypt` /
`decrypt` need the project's `key_salt` — fetch it from the project row.

### 3.4 Migration command

Add `locci-secrets migrate-project-keys` subcommand — same pattern as the
`migrate-encryption` command from Phase 0. Iterates all secrets, decrypts with
the old global key, re-encrypts with the new per-project key.

**Run order:**

1. Apply SQL migration (`just migrate-file migrations/004_secret_key_version.pg.sql`)
2. `locci-secrets migrate-project-keys --dry-run`
3. `locci-secrets migrate-project-keys`
4. Update `.sqlx` cache (`just sqlx-prepare`)

---

## Phase 4 — Audit log

**Goal:** know who fetched what, when, and from where. Required for any
compliance story (SOC 2, ISO 27001).

**Migration required:** `005_audit_log.pg.sql`

### 4.1 Schema

```sql
-- migrations/005_audit_log.pg.sql
CREATE TABLE IF NOT EXISTS audit_log (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    project_id  UUID REFERENCES projects(id) ON DELETE SET NULL,
    token_id    UUID REFERENCES api_tokens(id) ON DELETE SET NULL,
    action      TEXT NOT NULL,   -- 'secret.read', 'secret.write', 'secret.delete',
                                 -- 'token.create', 'token.revoke', 'inject'
    resource_id UUID,            -- the secret or token acted on
    environment TEXT,
    ip_address  TEXT,
    user_agent  TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_audit_project ON audit_log (project_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_audit_token   ON audit_log (token_id,   created_at DESC);
```

### 4.2 Audit middleware

```rust
// crates/http/src/audit.rs
pub async fn audit_middleware(
    State(s): State<SharedState>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let ip         = extract_ip(&request);
    let user_agent = extract_user_agent(&request);
    let response   = next.run(request).await;
    // log asynchronously — don't block the response
    tokio::spawn(write_audit_entry(s, ip, user_agent, ...));
    response
}
```

Apply after `require_auth` so the token identity is available.

### 4.3 Audit API endpoints

```
GET /api/v1/projects/:id/audit?limit=100&before=<cursor>
```

Returns paginated audit log entries for a project. Protected by auth.

### 4.4 Audit retention policy

Add to `ServeArgs`:

```rust
#[arg(long, env = "LOCCI_SECRETS_AUDIT_RETENTION_DAYS", default_value = "90")]
pub audit_retention_days: i64,
```

Background task (spawned in `serve()`) runs nightly:

```sql
DELETE FROM audit_log WHERE created_at < now() - ($1 || ' days')::INTERVAL;
```

---

## Phase 5 — OIDC / platform attestation

**Goal:** eliminate static tokens entirely for services. Services prove their
identity via a platform JWT (OpenAuth or Keycloak) and receive short-lived
Locci tokens in exchange.

**Migration required:** `006_identity_providers.pg.sql`

### 5.1 Schema

```sql
-- migrations/006_identity_providers.pg.sql
CREATE TABLE IF NOT EXISTS identity_providers (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name        TEXT NOT NULL,
    issuer      TEXT NOT NULL UNIQUE,   -- OIDC issuer URL
    jwks_url    TEXT NOT NULL,          -- JWKS endpoint for signature verification
    project_id  UUID REFERENCES projects(id) ON DELETE CASCADE,
    environment TEXT NOT NULL DEFAULT '*',
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_idp_issuer ON identity_providers (issuer);
```

### 5.2 Token exchange endpoint

```
POST /api/v1/auth/token
Content-Type: application/json
{
  "grant_type":   "urn:ietf:params:oauth:grant-type:jwt-bearer",
  "assertion":    "<signed JWT from auth.locci.cloud or Keycloak>",
  "project_id":   "<uuid>",
  "environment":  "production",
  "ttl_hours":    1
}

Response:
{
  "token":      "lsk_...",
  "expires_in": 3600,
  "token_type": "Bearer"
}
```

**This endpoint is unauthenticated** — the JWT itself is the credential.

### 5.3 JWT verification

Add to `crates/http/Cargo.toml`:

```toml
jsonwebtoken = "9"
moka         = { version = "0.12", features = ["future"] }  # async JWKS cache
```

```rust
// crates/http/src/oidc.rs

use moka::future::Cache;
use std::sync::Arc;
use std::time::Duration;

pub struct JwksCache {
    inner: Cache<String, Arc<jsonwebtoken::jwk::JwkSet>>,
}

impl JwksCache {
    pub fn new() -> Self {
        Self {
            inner: Cache::builder()
                .max_capacity(64)
                .time_to_live(Duration::from_secs(300))  // 5 min TTL
                .build(),
        }
    }

    pub async fn get(&self, jwks_url: &str) -> anyhow::Result<Arc<jsonwebtoken::jwk::JwkSet>> {
        if let Some(cached) = self.inner.get(jwks_url).await {
            return Ok(cached);
        }
        let jwks: jsonwebtoken::jwk::JwkSet = reqwest::get(jwks_url)
            .await?
            .json()
            .await?;
        let arc = Arc::new(jwks);
        self.inner.insert(jwks_url.to_string(), arc.clone()).await;
        Ok(arc)
    }
}
```

Add `jwks_cache: Arc<JwksCache>` to `AppState`. Initialize in `build_router`.

### 5.4 Identity provider management (CLI + API)

```bash
# register auth.locci.cloud as a trusted provider for a project
locci-secrets idp add \
  --name "auth.locci.cloud" \
  --issuer "https://auth.locci.cloud" \
  --jwks-url "https://auth.locci.cloud/.well-known/jwks.json" \
  --project <uuid> \
  --env production

# register Keycloak
locci-secrets idp add \
  --name "keycloak-prod" \
  --issuer "https://keycloak.example.com/realms/prod" \
  --jwks-url "https://keycloak.example.com/realms/prod/protocol/openid-connect/certs" \
  --project <uuid>
```

### 5.5 SDK OIDC support

```rust
// Rust SDK — auth.locci.cloud flow
let client = LocciSecrets::builder()
    .api_url("https://secrets.locci.cloud")
    .oidc(OidcConfig {
        token_endpoint: "https://auth.locci.cloud/token",
        client_id:      "my-service",
        client_secret:  std::env::var("OIDC_CLIENT_SECRET")?,
        project_id:     "uuid",
        environment:    "production",
    })
    .build();

// SDK handles token exchange + renewal automatically
client.inject_to_env("production").await?;
```

```ts
// TypeScript SDK
const client = new LocciSecrets({
  apiUrl: "https://secrets.locci.cloud",
  oidc: {
    tokenEndpoint: "https://auth.locci.cloud/token",
    clientId: "my-service",
    clientSecret: process.env.OIDC_CLIENT_SECRET!,
    projectId: "uuid",
    environment: "production",
  },
});
```

### 5.6 Supported identity providers at launch

| Provider                      | Flow                    | Notes                                          |
| ----------------------------- | ----------------------- | ---------------------------------------------- |
| `auth.locci.cloud` (OpenAuth) | OIDC client_credentials | Already integrated across Locci ecosystem      |
| Keycloak                      | OIDC client_credentials | Standard OIDC, drop-in                         |
| GitHub Actions                | OIDC JWT                | `ACTIONS_ID_TOKEN_REQUEST_URL` — useful for CI |
| Any OIDC-compliant IdP        | OIDC client_credentials | Validated by JWKS                              |

---

## Phase 6 — `secure-string` for in-memory secret values

**Goal:** zero the decrypted plaintext from RAM as soon as it leaves the
handler. Protects against memory dumps and swap file leaks.

**No migration required. No API change.**

### 6.1 Add dependency

```toml
# crates/http/Cargo.toml
secure-string = "0.3"
```

### 6.2 Wrap decrypt output

```rust
use secure_string::SecureString;

// in crates/http/src/crypto.rs
pub fn decrypt(encoded: &str, master_key: &str) -> Result<SecureString> {
    // ... existing AES-GCM decrypt ...
    let plaintext_bytes = cipher.decrypt(...)?;
    let s = String::from_utf8(plaintext_bytes)
        .map_err(|e| SecretsError::Decryption(e.to_string()))?;
    Ok(SecureString::from(s))
    // plaintext_bytes is zeroed when SecureString drops
}
```

### 6.3 Handler usage

```rust
// secrets.rs — the SecureString is only alive for the duration of serialization
let secure_value = decrypt(&secret.encrypted_value, &s.master_key)?;
let response = SecretWithValue {
    value: secure_value.unsecure().to_string(),
    // ...
};
// secure_value is zeroed here on drop — before the response is even sent
Ok(Json(response))
```

### 6.4 Scope

Apply to all decrypt call sites:

- `routes/secrets.rs` — `list`, `get_one`, `update`
- `routes/inject.rs` — the inject bundle construction loop

---

## Phase 7 — Key versioning & rotation

**Goal:** enable master key rotation without downtime. Each secret tracks which
key version encrypted it. Old versions are kept (read-only) until all secrets
are migrated.

**Migration required:** `007_key_versions.pg.sql`

### 7.1 Schema

```sql
-- migrations/007_key_versions.pg.sql
CREATE TABLE IF NOT EXISTS master_key_versions (
    version     INTEGER PRIMARY KEY,
    key_hint    TEXT NOT NULL,       -- last 4 chars of the key, for debugging
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    retired_at  TIMESTAMPTZ          -- NULL = current key
);

ALTER TABLE secrets ADD COLUMN IF NOT EXISTS key_version INTEGER NOT NULL DEFAULT 1;

CREATE INDEX IF NOT EXISTS idx_secrets_key_version ON secrets (key_version);
```

### 7.2 ServeArgs — multiple key support

```rust
// Support multiple keys: current + retired
// LOCCI_SECRETS_MASTER_KEY=<current>
// LOCCI_SECRETS_MASTER_KEY_V1=<retired key version 1>
// LOCCI_SECRETS_MASTER_KEY_V2=<retired key version 2>
```

The server loads all versions. Decryption tries the version stored in the
`key_version` column. Encryption always uses the current (highest version)
key.

### 7.3 Rotation command

```bash
# generate new key
NEW_KEY=$(openssl rand -hex 32)

# set in .env as LOCCI_SECRETS_MASTER_KEY, move old to LOCCI_SECRETS_MASTER_KEY_V1

# rotate all secrets to new key
locci-secrets rotate-key \
  --old-key $OLD_KEY \
  --new-key $NEW_KEY \
  --database-url $LOCCI_SECRETS_DATABASE_URL
```

---

## Phase 8 — Observability

**Goal:** production visibility without external dependencies.

**No migration required initially.**

### 8.1 Prometheus metrics endpoint

```
GET /metrics  (unauthenticated — scrape from internal network only)
```

Metrics:

- `locci_secrets_requests_total{method, route, status}` — request counter
- `locci_secrets_request_duration_seconds{route}` — latency histogram
- `locci_secrets_inject_calls_total{project_id, environment}` — injection usage
- `locci_secrets_auth_failures_total{reason}` — failed auth attempts
- `locci_secrets_decryption_errors_total` — decrypt failures (key mismatch etc)

Add to `crates/http/Cargo.toml`:

```toml
prometheus = "0.13"
```

### 8.2 Structured JSON logging

```rust
// crates/cli/src/commands/serve.rs — replace fmt subscriber
tracing_subscriber::fmt()
    .json()                    // structured JSON instead of human-readable
    .with_env_filter(filter)
    .init();
```

Add `--log-format text|json` flag to `ServeArgs`. Default `text` for local dev,
`json` for production (easier to ingest into Grafana Loki, CloudWatch, etc).

### 8.3 Request IDs

```rust
// add to lib.rs middleware stack
use tower_http::request_id::{MakeRequestId, RequestId, SetRequestIdLayer};

app.layer(SetRequestIdLayer::x_request_id(MakeRequestIdUuid))
```

Propagate `x-request-id` through tracing spans. Every log line includes the
request ID — correlate across distributed services.

---

## Summary table

| Phase | What                       | Migration | API change    | Breaking               |
| ----- | -------------------------- | --------- | ------------- | ---------------------- |
| 1     | Stability fixes            | None      | None          | No                     |
| 2     | Short-lived tokens         | `003`     | Additive      | No                     |
| 3     | Per-project key derivation | `004`     | Internal only | Requires migration run |
| 4     | Audit log                  | `005`     | Additive      | No                     |
| 5     | OIDC attestation           | `006`     | Additive      | No                     |
| 6     | Secure memory              | None      | None          | No                     |
| 7     | Key versioning & rotation  | `007`     | Additive      | Requires migration run |
| 8     | Observability              | None      | Additive      | No                     |

---

## Recommended order for `thanos` deployment

```
Phase 1 → deploy → verify
Phase 2 → deploy → set TTL on all existing tokens
Phase 6 → deploy (no migration, safest)
Phase 4 → deploy → verify audit trail
Phase 3 → run migration dry-run → run migration → sqlx-prepare → deploy
Phase 5 → register auth.locci.cloud as IdP → test exchange → migrate services
Phase 7 → rotate master key → verify → retire old key env vars
Phase 8 → wire Prometheus → set up Grafana dashboard
```

---

## What NOT to do

- Do not run Phase 3 and Phase 7 simultaneously — both touch encryption.
  Complete and verify one before starting the other.
- Do not retire Phase 5's static tokens until all services have been migrated
  to OIDC — there will be a transition period where both coexist.
- Do not add Phase 8 metrics before Phase 4 audit log — the audit log provides
  the business-level trail; metrics provide the operational view. Order matters
  for incident correlation.
- Do not skip Phase 1. The expiry enforcement gap in `require_auth` is a real
  security issue with tokens that have `expires_at` set.
