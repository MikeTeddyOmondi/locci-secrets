pub mod project;
pub mod run;
pub mod secret;
pub mod serve;
pub mod token;

use reqwest::Client;

/// Thin HTTP client shared across all client-side commands
pub struct ApiClient {
    pub base: String,
    pub token: String,
    pub http: Client,
}

impl ApiClient {
    pub fn new(base: String, token: String) -> Self {
        Self { base, token, http: Client::new() }
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}/api/v1{}", self.base.trim_end_matches('/'), path)
    }
}
