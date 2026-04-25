use locci_secrets_db::Repos;
use std::sync::Arc;

pub struct AppState {
    pub projects: locci_secrets_db::ProjectRepo,
    pub secrets: locci_secrets_db::SecretRepo,
    pub tokens: locci_secrets_db::ApiTokenRepo,
    pub master_key: String,
}

impl AppState {
    pub fn new(repos: Repos, master_key: String) -> Self {
        Self {
            projects: repos.projects,
            secrets: repos.secrets,
            tokens: repos.tokens,
            master_key,
        }
    }
}

pub type SharedState = Arc<AppState>;
