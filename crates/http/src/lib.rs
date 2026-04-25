pub mod auth;
pub mod crypto;
pub mod error;
pub mod routes;
pub mod state;

pub use state::AppState;

use crate::{auth::require_auth, state::SharedState};
use axum::{middleware, routing::get_service, Router};
use locci_secrets_db::Repos;
use std::path::PathBuf;
use std::sync::Arc;
use tower_http::{cors::CorsLayer, services::ServeDir, trace::TraceLayer};

pub struct ServerConfig {
    pub bind: String,
    pub master_key: String,
    pub web_enabled: bool,
    pub web_dir: PathBuf,
}

pub async fn build_router(repos: Repos, cfg: &ServerConfig) -> Router {
    let state: SharedState = Arc::new(AppState::new(repos, cfg.master_key.clone()));

    let inject = routes::inject::router().with_state(state.clone());

    let protected = Router::new()
        .merge(routes::projects::router())
        .merge(routes::secrets::router())
        .merge(routes::tokens::router())
        .route_layer(middleware::from_fn_with_state(state.clone(), require_auth))
        .with_state(state.clone());

    let api = Router::new().merge(protected).merge(inject);

    let mut app = Router::new().nest("/api/v1", api);

    if cfg.web_enabled {
        tracing::info!("Web UI enabled, serving from {:?}", cfg.web_dir);
        app = app.fallback_service(get_service(ServeDir::new(&cfg.web_dir)));
    }

    app.layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
}

pub async fn serve(repos: Repos, cfg: ServerConfig) -> anyhow::Result<()> {
    let app = build_router(repos, &cfg).await;
    let listener = tokio::net::TcpListener::bind(&cfg.bind).await?;
    tracing::info!("Locci Secrets service listening on http://{}", cfg.bind);
    axum::serve(listener, app).await?;
    Ok(())
}
