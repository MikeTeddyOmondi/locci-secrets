use clap::Args;
use std::path::PathBuf;

#[derive(Args)]
pub struct ServeArgs {
    /// Host and port to listen on
    #[arg(long, env = "LOCCI_SECRETS_BIND", default_value = "0.0.0.0:4000")]
    pub bind: String,

    /// Database URL (sqlite:// or postgres://)
    #[arg(
        long,
        env = "LOCCI_SECRETS_DATABASE_URL",
        default_value = "postgres://user:pass@localhost/locci_secrets"
    )]
    pub database_url: String,

    /// Master encryption key — keep this secret and back it up
    #[arg(long, env = "LOCCI_SECRETS_MASTER_KEY")]
    pub master_key: String,

    /// Enable the web UI (served as static files)
    #[arg(long, default_value_t = false)]
    pub web: bool,

    /// Directory containing the web UI static files
    #[arg(long, env = "LOCCI_SECRETS_WEB_DIR", default_value = "./web")]
    pub web_dir: PathBuf,

    /// Run database migrations on startup
    #[arg(long, default_value_t = true)]
    pub migrate: bool,
}

pub async fn run(args: ServeArgs) -> anyhow::Result<()> {
    tracing::info!("Connecting to database...");
    let (pool, repos) = locci_secrets_db::connect(&args.database_url).await?;

    if args.migrate {
        tracing::info!("Running migrations...");
        locci_secrets_db::run_migrations(&pool).await?;
        tracing::info!("Migrations complete!");
    }

    let cfg = locci_secrets_http::ServerConfig {
        bind: args.bind,
        master_key: args.master_key,
        web_enabled: args.web,
        web_dir: args.web_dir,
    };

    locci_secrets_http::serve(repos, cfg).await?;
    Ok(())
}
