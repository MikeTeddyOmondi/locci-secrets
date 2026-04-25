mod commands;

use clap::{Parser, Subcommand};

/// Locci Secrets — manage env vars, API keys and certificates
/// without .env files.
///
/// Environment variables (prefix LOCCI_SECRETS_):
///   LOCCI_SECRETS_DATABASE_URL  — postgres://user:pass@localhost/locci_secrets
///   LOCCI_SECRETS_MASTER_KEY    — encryption master key (keep secret!)
///   LOCCI_SECRETS_BIND          — host:port (default 0.0.0.0:4000)
///   LOCCI_SECRETS_SERVER_URL    — server URL for client commands
///   LOCCI_SECRETS_TOKEN         — API token for client commands
#[derive(Parser)]
#[command(
    name    = "locci-secrets",
    version,
    about   = "Locci Secrets — secrets management without .env files",
    long_about = None,
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the Locci Secrets HTTP server
    Serve(commands::serve::ServeArgs),

    /// Manage projects
    #[command(subcommand)]
    Project(commands::project::ProjectCmd),

    /// Manage secrets within a project
    #[command(subcommand)]
    Secret(commands::secret::SecretCmd),

    /// Manage API tokens
    #[command(subcommand)]
    Token(commands::token::TokenCmd),

    /// Inject secrets into a child process's environment (no .env needed)
    Run(commands::run::RunArgs),
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env("LOCCI_SECRETS_LOG")
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Serve(args) => commands::serve::run(args).await,
        Commands::Project(cmd) => commands::project::run(cmd).await,
        Commands::Secret(cmd) => commands::secret::run(cmd).await,
        Commands::Token(cmd) => commands::token::run(cmd).await,
        Commands::Run(args) => commands::run::run(args).await,
    }
}
