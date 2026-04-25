//! # bundle
//!
//! Fetch secrets as a bundle without injecting into `std::env`.
//! Useful when you want to pass secrets explicitly rather than
//! relying on environment variable lookup.
//!
//! Run:
//!   LOCCI_SECRETS_TOKEN=lsk_... \
//!   LOCCI_SECRETS_SERVER_URL=http://localhost:4000 \
//!     cargo run --example bundle

use locci_secrets_sdk::LocciSecrets;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let client = LocciSecrets::new(
        std::env::var("LOCCI_SECRETS_TOKEN").expect("LOCCI_SECRETS_TOKEN not set"),
        std::env::var("LOCCI_SECRETS_SERVER_URL")
            .unwrap_or_else(|_| "http://localhost:4000".into()),
    );

    // fetch without touching process environment
    let bundle = client.inject("production").await?;

    println!("fetched {} secrets", bundle.size());

    // access individually
    if let Some(db) = bundle.get("DATABASE_URL") {
        println!("DATABASE_URL = {}", db);
    }

    // or use the full map
    let map = bundle.to_object();
    for (key, value) in &map {
        // mask values in logs — show only first 4 chars
        let masked = if value.len() > 4 {
            format!("{}...", &value[..4])
        } else {
            "****".into()
        };
        println!("  {} = {}", key, masked);
    }

    Ok(())
}
