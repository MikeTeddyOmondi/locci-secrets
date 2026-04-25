//! # manage
//!
//! Full CRUD walkthrough — create a project, set secrets, list them,
//! update one, then clean up.
//!
//! Run:
//!   LOCCI_SECRETS_TOKEN=lsk_... \
//!   LOCCI_SECRETS_SERVER_URL=http://localhost:4000 \
//!     cargo run --example manage

use locci_secrets_sdk::LocciSecrets;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let client = LocciSecrets::new(
        std::env::var("LOCCI_SECRETS_TOKEN").expect("LOCCI_SECRETS_TOKEN not set"),
        std::env::var("LOCCI_SECRETS_SERVER_URL")
            .unwrap_or_else(|_| "http://localhost:4000".into()),
    );

    // ── 1. Create a project ───────────────────────────────────────────────────
    println!("creating project...");
    let project = client
        .create_project("sdk-example", Some("created by the Rust SDK example"))
        .await?;
    println!("  ✓ project: {} ({})", project.name, project.id);

    // ── 2. Set secrets ────────────────────────────────────────────────────────
    println!("\nsetting secrets...");

    let db_secret = client.set_secret(&project.id.to_string(), locci_secrets_sdk::CreateSecretInput {
        environment: "production".into(),
        key:         "DATABASE_URL".into(),
        value:       "postgres://user:pass@db/myapp".into(),
        kind:        Some("env_var".into()),
        comment:     Some("primary database".into()),
    }).await?;
    println!("  ✓ DATABASE_URL ({})", db_secret.id);

    let api_secret = client.set_secret(&project.id.to_string(), locci_secrets_sdk::CreateSecretInput {
        environment: "production".into(),
        key:         "STRIPE_SECRET_KEY".into(),
        value:       "sk_live_example_key".into(),
        kind:        Some("api_key".into()),
        comment:     Some("Stripe live key".into()),
    }).await?;
    println!("  ✓ STRIPE_SECRET_KEY ({})", api_secret.id);

    // ── 3. List secrets ───────────────────────────────────────────────────────
    println!("\nlisting secrets in production...");
    let secrets = client.list_secrets(&project.id.to_string(), "production").await?;
    for s in &secrets {
        println!("  {} = {} [{}]", s.key, s.value, s.kind);
    }

    // ── 4. Update a secret ────────────────────────────────────────────────────
    println!("\nupdating DATABASE_URL...");
    let updated = client.update_secret(
        &project.id.to_string(),
        &db_secret.id.to_string(),
        locci_secrets_sdk::UpdateSecretPatch {
            value:   Some("postgres://user:newpass@db/myapp".into()),
            comment: None,
        },
    ).await?;
    println!("  ✓ updated: {}", updated.value);

    // ── 5. Create an API token scoped to this project ─────────────────────────
    println!("\ncreating API token...");
    let token_result = client.create_token(
        &project.id.to_string(),
        locci_secrets_sdk::CreateTokenInput {
            name:        "ci-pipeline".into(),
            environment: "production".into(),
            expires_at:  None,
        },
    ).await?;
    println!("  ✓ token: {}", token_result.raw);
    println!("  (save this — it won't be shown again)");

    // ── 6. Clean up ───────────────────────────────────────────────────────────
    println!("\ncleaning up...");
    client.delete_project(&project.id.to_string()).await?;
    println!("  ✓ project deleted");

    println!("\ndone.");
    Ok(())
}
