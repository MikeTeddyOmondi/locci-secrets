use clap::{Args, Subcommand};
use super::ApiClient;

#[derive(Subcommand)]
pub enum ProjectCmd {
    /// List all projects
    List(ClientArgs),
    /// Create a new project
    Create(CreateArgs),
    /// Delete a project
    Delete(DeleteArgs),
}

#[derive(Args)]
pub struct ClientArgs {
    #[arg(long, env = "LOCCI_SECRETS_SERVER_URL", default_value = "http://localhost:4000")]
    pub server: String,
    #[arg(long, env = "LOCCI_SECRETS_TOKEN", default_value = "")]
    pub token: String,
}

#[derive(Args)]
pub struct CreateArgs {
    #[command(flatten)]
    pub client: ClientArgs,
    /// Project name
    #[arg(short, long)]
    pub name: String,
    /// Optional description
    #[arg(short, long)]
    pub description: Option<String>,
}

#[derive(Args)]
pub struct DeleteArgs {
    #[command(flatten)]
    pub client: ClientArgs,
    /// Project ID
    pub id: String,
}

pub async fn run(cmd: ProjectCmd) -> anyhow::Result<()> {
    match cmd {
        ProjectCmd::List(args) => {
            let client = ApiClient::new(args.server, args.token);
            let res: serde_json::Value = client.http
                .get(client.url("/projects"))
                .bearer_auth(&client.token)
                .send().await?
                .json().await?;
            println!("{}", serde_json::to_string_pretty(&res)?);
        }
        ProjectCmd::Create(args) => {
            let client = ApiClient::new(args.client.server, args.client.token);
            let body = serde_json::json!({
                "name": args.name,
                "description": args.description,
            });
            let res: serde_json::Value = client.http
                .post(client.url("/projects"))
                .bearer_auth(&client.token)
                .json(&body)
                .send().await?
                .json().await?;
            println!("{}", serde_json::to_string_pretty(&res)?);
        }
        ProjectCmd::Delete(args) => {
            let client = ApiClient::new(args.client.server, args.client.token);
            client.http
                .delete(client.url(&format!("/projects/{}", args.id)))
                .bearer_auth(&client.token)
                .send().await?;
            println!("project {} deleted", args.id);
        }
    }
    Ok(())
}
