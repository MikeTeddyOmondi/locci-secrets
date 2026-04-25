use clap::{Args, Subcommand};
use super::ApiClient;

#[derive(Subcommand)]
pub enum SecretCmd {
    /// List secrets for a project + environment
    List(ListArgs),
    /// Set (create or update) a secret
    Set(SetArgs),
    /// Delete a secret
    Delete(DeleteArgs),
    /// Export secrets as shell export statements
    Export(ListArgs),
}

#[derive(Args)]
pub struct ListArgs {
    #[arg(long, env = "LOCCI_SECRETS_SERVER_URL", default_value = "http://localhost:4000")]
    pub server: String,
    #[arg(long, env = "LOCCI_SECRETS_TOKEN", default_value = "")]
    pub token: String,
    /// Project ID
    #[arg(short, long)]
    pub project: String,
    /// Environment name
    #[arg(short, long, default_value = "production")]
    pub env: String,
}

#[derive(Args)]
pub struct SetArgs {
    #[arg(long, env = "LOCCI_SECRETS_SERVER_URL", default_value = "http://localhost:4000")]
    pub server: String,
    #[arg(long, env = "LOCCI_SECRETS_TOKEN", default_value = "")]
    pub token: String,
    #[arg(short, long)]
    pub project: String,
    #[arg(short, long, default_value = "production")]
    pub env: String,
    /// Secret key e.g. DATABASE_URL
    pub key: String,
    /// Secret value
    pub value: String,
    /// Optional comment
    #[arg(short, long)]
    pub comment: Option<String>,
}

#[derive(Args)]
pub struct DeleteArgs {
    #[arg(long, env = "LOCCI_SECRETS_SERVER_URL", default_value = "http://localhost:4000")]
    pub server: String,
    #[arg(long, env = "LOCCI_SECRETS_TOKEN", default_value = "")]
    pub token: String,
    #[arg(short, long)]
    pub project: String,
    pub id: String,
}

pub async fn run(cmd: SecretCmd) -> anyhow::Result<()> {
    match cmd {
        SecretCmd::List(args) => {
            let client = ApiClient::new(args.server, args.token);
            let res: serde_json::Value = client.http
                .get(client.url(&format!("/projects/{}/secrets?env={}", args.project, args.env)))
                .bearer_auth(&client.token)
                .send().await?
                .json().await?;
            println!("{}", serde_json::to_string_pretty(&res)?);
        }

        SecretCmd::Export(args) => {
            let client = ApiClient::new(args.server, args.token);
            let res: Vec<serde_json::Value> = client.http
                .get(client.url(&format!("/projects/{}/secrets?env={}", args.project, args.env)))
                .bearer_auth(&client.token)
                .send().await?
                .json().await?;
            // Print shell export statements — pipe into eval or source
            for s in res {
                if let (Some(k), Some(v)) = (s["key"].as_str(), s["value"].as_str()) {
                    println!("export {}='{}'", k, v.replace('\'', "'\\''"));
                }
            }
        }

        SecretCmd::Set(args) => {
            let client = ApiClient::new(args.server, args.token);
            let body = serde_json::json!({
                "environment": args.env,
                "key":         args.key,
                "value":       args.value,
                "kind":        "generic",
                "comment":     args.comment,
            });
            let res: serde_json::Value = client.http
                .post(client.url(&format!("/projects/{}/secrets", args.project)))
                .bearer_auth(&client.token)
                .json(&body)
                .send().await?
                .json().await?;
            println!("{}", serde_json::to_string_pretty(&res)?);
        }

        SecretCmd::Delete(args) => {
            let client = ApiClient::new(args.server, args.token);
            client.http
                .delete(client.url(&format!("/projects/{}/secrets/{}", args.project, args.id)))
                .bearer_auth(&client.token)
                .send().await?;
            println!("secret {} deleted", args.id);
        }
    }
    Ok(())
}
