use clap::{Args, Subcommand};
use super::ApiClient;

#[derive(Subcommand)]
pub enum TokenCmd {
    /// List tokens for a project
    List(ListArgs),
    /// Create a new API token
    Create(CreateArgs),
    /// Revoke (delete) a token
    Revoke(RevokeArgs),
}

#[derive(Args)]
pub struct ListArgs {
    #[arg(long, env = "LOCCI_SECRETS_SERVER_URL", default_value = "http://localhost:4000")]
    pub server: String,
    #[arg(long, env = "LOCCI_SECRETS_TOKEN", default_value = "")]
    pub token: String,
    #[arg(short, long)]
    pub project: String,
}

#[derive(Args)]
pub struct CreateArgs {
    #[arg(long, env = "LOCCI_SECRETS_SERVER_URL", default_value = "http://localhost:4000")]
    pub server: String,
    #[arg(long, env = "LOCCI_SECRETS_TOKEN", default_value = "")]
    pub token: String,
    #[arg(short, long)]
    pub project: String,
    /// Human-readable token name e.g. "ci-pipeline"
    #[arg(short, long)]
    pub name: String,
    /// Which environment this token may access
    #[arg(short, long, default_value = "production")]
    pub env: String,
}

#[derive(Args)]
pub struct RevokeArgs {
    #[arg(long, env = "LOCCI_SECRETS_SERVER_URL", default_value = "http://localhost:4000")]
    pub server: String,
    #[arg(long, env = "LOCCI_SECRETS_TOKEN", default_value = "")]
    pub token: String,
    #[arg(short, long)]
    pub project: String,
    pub id: String,
}

pub async fn run(cmd: TokenCmd) -> anyhow::Result<()> {
    match cmd {
        TokenCmd::List(args) => {
            let client = ApiClient::new(args.server, args.token);
            let res: serde_json::Value = client.http
                .get(client.url(&format!("/projects/{}/tokens", args.project)))
                .bearer_auth(&client.token)
                .send().await?
                .json().await?;
            println!("{}", serde_json::to_string_pretty(&res)?);
        }

        TokenCmd::Create(args) => {
            let client = ApiClient::new(args.server, args.token);
            let body = serde_json::json!({
                "project_id":  args.project,
                "name":        args.name,
                "environment": args.env,
            });
            let res: serde_json::Value = client.http
                .post(client.url(&format!("/projects/{}/tokens", args.project)))
                .bearer_auth(&client.token)
                .json(&body)
                .send().await?
                .json().await?;

            // Highlight the raw token — shown only once
            eprintln!("\n⚠️  Save this token — it will not be shown again:\n");
            if let Some(raw) = res["raw"].as_str() {
                println!("{}", raw);
            } else {
                println!("{}", serde_json::to_string_pretty(&res)?);
            }
        }

        TokenCmd::Revoke(args) => {
            let client = ApiClient::new(args.server, args.token);
            client.http
                .delete(client.url(&format!("/projects/{}/tokens/{}", args.project, args.id)))
                .bearer_auth(&client.token)
                .send().await?;
            println!("token {} revoked", args.id);
        }
    }
    Ok(())
}
