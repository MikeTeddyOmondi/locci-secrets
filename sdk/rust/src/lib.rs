//! # Locci Secrets Rust SDK
//!
//! Fetch and inject secrets at runtime — no `.env` files, no `dotenv` crate.
//!
//! ## Quick start
//!
//! ```rust,no_run
//! use locci_secrets_sdk::LocciSecrets;
//!
//! #[tokio::main]
//! async fn main() -> anyhow::Result<()> {
//!     let client = LocciSecrets::new(
//!         std::env::var("LOCCI_SECRETS_TOKEN")?,
//!         std::env::var("LOCCI_SECRETS_SERVER_URL")
//!             .unwrap_or_else(|_| "http://localhost:4000".into()),
//!     );
//!
//!     // inject all production secrets into process env — no .env file needed
//!     client.inject_to_env("production").await?;
//!
//!     // now std::env::var("DATABASE_URL") works
//!     Ok(())
//! }
//! ```

use std::collections::HashMap;
use locci_secrets_core::EnvBundle;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LocciSecretsError {
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("server error {status}: {body}")]
    Server { status: u16, body: String },
}

pub type Result<T> = std::result::Result<T, LocciSecretsError>;

// ── Input types ───────────────────────────────────────────────────────────────

pub struct CreateSecretInput {
    pub environment: String,
    pub key:         String,
    pub value:       String,
    pub kind:        Option<String>,
    pub comment:     Option<String>,
}

pub struct UpdateSecretPatch {
    pub value:   Option<String>,
    pub comment: Option<String>,
}

pub struct CreateTokenInput {
    pub name:        String,
    pub environment: String,
    pub expires_at:  Option<String>,
}

// ── SecretBundle ──────────────────────────────────────────────────────────────

pub struct SecretBundle {
    pub inner: EnvBundle,
}

impl SecretBundle {
    /// Inject all secrets into the current process environment.
    pub fn export_to_env(&self) {
        for (key, value) in &self.inner.secrets {
            unsafe { std::env::set_var(key, value); }
        }
    }

    /// Get a single secret by key.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.inner.secrets.get(key).map(|s| s.as_str())
    }

    /// Return all secrets as a plain map.
    pub fn to_object(&self) -> HashMap<String, String> {
        self.inner.secrets.clone()
    }

    /// Number of secrets in this bundle.
    pub fn size(&self) -> usize {
        self.inner.secrets.len()
    }
}

// ── Response types ────────────────────────────────────────────────────────────

#[derive(Debug, serde::Deserialize)]
pub struct Project {
    pub id:          uuid::Uuid,
    pub name:        String,
    pub description: Option<String>,
    pub created_at:  String,
    pub updated_at:  String,
}

#[derive(Debug, serde::Deserialize)]
pub struct Secret {
    pub id:          uuid::Uuid,
    pub project_id:  uuid::Uuid,
    pub environment: String,
    pub key:         String,
    pub value:       String,
    pub kind:        String,
    pub comment:     Option<String>,
    pub created_at:  String,
    pub updated_at:  String,
}

#[derive(Debug, serde::Deserialize)]
pub struct ApiToken {
    pub id:          uuid::Uuid,
    pub project_id:  uuid::Uuid,
    pub name:        String,
    pub environment: String,
    pub created_at:  String,
    pub expires_at:  Option<String>,
}

#[derive(Debug, serde::Deserialize)]
pub struct ApiTokenCreated {
    pub token: ApiToken,
    pub raw:   String,
}

// ── Client ────────────────────────────────────────────────────────────────────

pub struct LocciSecrets {
    token: String,
    base:  String,
    http:  reqwest::Client,
}

impl LocciSecrets {
    pub fn new(token: impl Into<String>, base_url: impl Into<String>) -> Self {
        Self {
            token: token.into(),
            base:  base_url.into().trim_end_matches('/').to_string(),
            http:  reqwest::Client::new(),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}/api/v1{}", self.base, path)
    }

    async fn request<T: serde::de::DeserializeOwned>(
        &self,
        method: &str,
        path:   &str,
        body:   Option<serde_json::Value>,
    ) -> Result<T> {
        let mut req = self.http
            .request(method.parse().expect("valid method"), self.url(path))
            .bearer_auth(&self.token)
            .header("Content-Type", "application/json");

        if let Some(b) = body { req = req.json(&b); }

        let resp = req.send().await?;

        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let body   = resp.text().await.unwrap_or_default();
            return Err(LocciSecretsError::Server { status, body });
        }

        Ok(resp.json().await?)
    }

    async fn delete_req(&self, path: &str) -> Result<()> {
        let resp = self.http
            .delete(self.url(path))
            .bearer_auth(&self.token)
            .send()
            .await?;
        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let body   = resp.text().await.unwrap_or_default();
            return Err(LocciSecretsError::Server { status, body });
        }
        Ok(())
    }

    // ── Injection ─────────────────────────────────────────────────────────────

    /// Fetch secrets for `environment` and return a [`SecretBundle`].
    pub async fn inject(&self, environment: &str) -> Result<SecretBundle> {
        let resp = self.http
            .get(self.url(&format!("/inject?env={}", environment)))
            .bearer_auth(&self.token)
            .send()
            .await?;

        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let body   = resp.text().await.unwrap_or_default();
            return Err(LocciSecretsError::Server { status, body });
        }

        Ok(SecretBundle { inner: resp.json::<EnvBundle>().await? })
    }

    /// Fetch secrets and inject them into the current process environment.
    /// Returns the number of secrets injected.
    pub async fn inject_to_env(&self, environment: &str) -> Result<usize> {
        let bundle = self.inject(environment).await?;
        let count  = bundle.size();
        bundle.export_to_env();
        Ok(count)
    }

    // ── Projects ──────────────────────────────────────────────────────────────

    pub async fn list_projects(&self) -> Result<Vec<Project>> {
        self.request("GET", "/projects", None).await
    }

    pub async fn get_project(&self, id: &str) -> Result<Project> {
        self.request("GET", &format!("/projects/{}", id), None).await
    }

    pub async fn create_project(&self, name: &str, description: Option<&str>) -> Result<Project> {
        self.request("POST", "/projects", Some(serde_json::json!({
            "name": name, "description": description,
        }))).await
    }

    pub async fn delete_project(&self, id: &str) -> Result<()> {
        self.delete_req(&format!("/projects/{}", id)).await
    }

    // ── Secrets ───────────────────────────────────────────────────────────────

    pub async fn list_secrets(&self, project_id: &str, env: &str) -> Result<Vec<Secret>> {
        self.request("GET", &format!("/projects/{}/secrets?env={}", project_id, env), None).await
    }

    pub async fn set_secret(&self, project_id: &str, input: CreateSecretInput) -> Result<Secret> {
        self.request("POST", &format!("/projects/{}/secrets", project_id), Some(serde_json::json!({
            "environment": input.environment,
            "key":         input.key,
            "value":       input.value,
            "kind":        input.kind,
            "comment":     input.comment,
        }))).await
    }

    pub async fn update_secret(&self, project_id: &str, secret_id: &str, patch: UpdateSecretPatch) -> Result<Secret> {
        self.request("PUT", &format!("/projects/{}/secrets/{}", project_id, secret_id), Some(serde_json::json!({
            "value":   patch.value,
            "comment": patch.comment,
        }))).await
    }

    pub async fn delete_secret(&self, project_id: &str, secret_id: &str) -> Result<()> {
        self.delete_req(&format!("/projects/{}/secrets/{}", project_id, secret_id)).await
    }

    // ── Tokens ────────────────────────────────────────────────────────────────

    pub async fn list_tokens(&self, project_id: &str) -> Result<Vec<ApiToken>> {
        self.request("GET", &format!("/projects/{}/tokens", project_id), None).await
    }

    pub async fn create_token(&self, project_id: &str, input: CreateTokenInput) -> Result<ApiTokenCreated> {
        self.request("POST", &format!("/projects/{}/tokens", project_id), Some(serde_json::json!({
            "project_id":  project_id,
            "name":        input.name,
            "environment": input.environment,
            "expires_at":  input.expires_at,
        }))).await
    }

    pub async fn revoke_token(&self, project_id: &str, token_id: &str) -> Result<()> {
        self.delete_req(&format!("/projects/{}/tokens/{}", project_id, token_id)).await
    }
}
