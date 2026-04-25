//! # inject
//!
//! Fetch all secrets for an environment and inject them into the current
//! process environment. After this call, `std::env::var("MY_KEY")` works
//! without any `.env` file or dotenv crate.
//!
//! Run:
//!   LOCCI_SECRETS_TOKEN=lsk_... \
//!   LOCCI_SECRETS_SERVER_URL=http://localhost:4000 \
//!     cargo run --example inject

use locci_secrets_sdk::LocciSecrets;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let token  = std::env::var("LOCCI_SECRETS_TOKEN")
        .expect("LOCCI_SECRETS_TOKEN not set");
    let server = std::env::var("LOCCI_SECRETS_SERVER_URL")
        .unwrap_or_else(|_| "http://localhost:4000".into());

    let client = LocciSecrets::new(token, server);

    let count = client.inject_to_env("production").await?;
    println!("✓ injected {} secrets into process environment", count);

    // secrets are now available as normal env vars
    if let Ok(db) = std::env::var("LOCCI_DATABASE_URL") {
        println!("LOCCI_DATABASE_URL = {}", db);
    }

    Ok(())
}
