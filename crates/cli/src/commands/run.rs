//! `locci-secrets run` — fetch secrets at runtime and exec a child process.
//!
//! Usage:
//!   locci-secrets run --project <id> --env production -- node server.js
//!   locci-secrets run --project <id> --env staging   -- cargo run
//!
//! This replaces `dotenv` / `.env` files entirely. The child process sees
//! all secrets as real environment variables, injected by the parent.

use clap::Args;

#[derive(Args)]
pub struct RunArgs {
    #[arg(
        long,
        env = "LOCCI_SECRETS_SERVER_URL",
        default_value = "http://localhost:4000"
    )]
    pub server: String,

    #[arg(long, env = "LOCCI_SECRETS_TOKEN")]
    pub token: String,

    /// Project UUID (not name)
    #[arg(short, long, env = "LOCCI_SECRETS_PROJECT")]
    pub project: String,

    #[arg(short, long, default_value = "production")]
    pub env: String,

    #[arg(last = true, required = true)]
    pub cmd: Vec<String>,
}

pub async fn run(args: RunArgs) -> anyhow::Result<()> {
    tracing::info!(
        "fetching secrets for project {} - env {}",
        args.project,
        args.env
    );

    let url = format!(
        "{}/api/v1/inject?env={}",
        args.server.trim_end_matches('/'),
        args.env
    );

    let client = reqwest::Client::new();
    let resp = client.get(&url).bearer_auth(&args.token).send().await?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("server error {}: {}", status, body);
    }

    let bundle: locci_secrets_core::EnvBundle = resp.json().await?;

    let count = bundle.secrets.len();
    tracing::info!(
        "injecting {} secret{}",
        count,
        if count == 1 { "" } else { "s" }
    );

    let (program, rest) = args
        .cmd
        .split_first()
        .ok_or_else(|| anyhow::anyhow!("no command specified"))?;

    let status = std::process::Command::new(program)
        .args(rest)
        .envs(&bundle.secrets)
        .status()?;

    std::process::exit(status.code().unwrap_or(1));
}
