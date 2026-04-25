# locci-secrets-sdk

Rust SDK for [Locci Secrets](https://github.com/locci-cloud/locci-secrets) — fetch and inject secrets at runtime without `.env` files or the `dotenv` crate.

## Installation

```toml
# Cargo.toml
[dependencies]
locci-secrets-sdk = { git = "https://github.com/locci-cloud/locci-secrets" }
tokio             = { version = "1", features = ["full"] }
```

## Quick start

```rust
use locci_secrets_sdk::LoccClient;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let client = LoccClient::new(
        std::env::var("LOCCI_SECRETS_TOKEN")?,
        std::env::var("LOCCI_SECRETS_SERVER_URL")
            .unwrap_or_else(|_| "http://localhost:4000".into()),
    );

    // fetch production secrets and set them as process env vars
    let count = client.inject_to_env("production").await?;
    println!("injected {} secrets", count);

    // now works like any other env var — no dotenv needed
    let db_url = std::env::var("DATABASE_URL")?;

    Ok(())
}
```

## Environment variables

| Variable                   | Description                                       |
| -------------------------- | ------------------------------------------------- |
| `LOCCI_SECRETS_TOKEN`      | API token (`lsk_...`)                             |
| `LOCCI_SECRETS_SERVER_URL` | Server base URL (default `http://localhost:4000`) |

## API

### Injection

```rust
// fetch and inject into process environment
let count = client.inject_to_env("production").await?;

// fetch without injecting — access secrets explicitly
let bundle = client.inject("production").await?;
let db     = bundle.get("DATABASE_URL");
let map    = bundle.to_object(); // HashMap<String, String>
let count  = bundle.size();
```

### Projects

```rust
let projects = client.list_projects().await?;
let project  = client.get_project("uuid").await?;

let project  = client.create_project("my-service", Some("description")).await?;

client.delete_project("uuid").await?;
```

### Secrets

```rust
use locci_secrets_sdk::CreateSecretInput;

let secrets = client.list_secrets("project-uuid", "production").await?;

let secret = client.set_secret("project-uuid", CreateSecretInput {
    environment: "production".into(),
    key:         "DATABASE_URL".into(),
    value:       "postgres://...".into(),
    kind:        Some("env_var".into()),
    comment:     Some("primary db".into()),
}).await?;

let updated = client.update_secret("project-uuid", "secret-uuid",
    locci_secrets_sdk::UpdateSecretPatch {
        value:   Some("postgres://new-value".into()),
        comment: None,
    }
).await?;

client.delete_secret("project-uuid", "secret-uuid").await?;
```

### Tokens

```rust
use locci_secrets_sdk::CreateTokenInput;

let tokens = client.list_tokens("project-uuid").await?;

let result = client.create_token("project-uuid", CreateTokenInput {
    name:        "ci-pipeline".into(),
    environment: "production".into(),
    expires_at:  None,
}).await?;

println!("token: {}", result.raw); // shown once — save it

client.revoke_token("project-uuid", "token-uuid").await?;
```

## Examples

All examples read `LOCCI_SECRETS_TOKEN` and `LOCCI_SECRETS_SERVER_URL` from the environment.

```bash
# inject secrets into process env
cargo run --example inject -p locci-secrets-sdk

# fetch without injecting
cargo run --example bundle -p locci-secrets-sdk

# full CRUD walkthrough
cargo run --example manage -p locci-secrets-sdk
```

Run with env vars inline:

```bash
LOCCI_SECRETS_TOKEN=lsk_... \
LOCCI_SECRETS_SERVER_URL=http://localhost:4000 \
  cargo run --example inject -p locci-secrets-sdk
```

## Secret kinds

| Kind          | Value                      |
| ------------- | -------------------------- |
| `env_var`     | Environment variable       |
| `api_key`     | API key or token           |
| `certificate` | TLS certificate or SSH key |
| `generic`     | Everything else            |

## Error handling

```rust
use locci_secrets_sdk::{SdkError, LoccClient};

match client.inject("production").await {
    Ok(bundle)                              => { /* use bundle */ }
    Err(SdkError::Server { status, body }) => eprintln!("server {}: {}", status, body),
    Err(SdkError::Http(e))                 => eprintln!("network: {}", e),
}
```

## License

Apache 2.0 — see [LICENSE](../../LICENSE).
