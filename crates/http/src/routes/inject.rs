//! Runtime injection endpoint.
//!
//! Services call `GET /api/v1/inject?env=production` with a bearer token.
//! They receive a flat JSON map of KEY -> VALUE which they load into their
//! process environment at startup — no .env files, no dotenv packages needed.
//!
//! Example (Rust SDK):
//!   let secrets = LoccClient::new(token, url).inject("production").await?;
//!   secrets.export_to_env(); // calls std::env::set_var for each key

use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use std::collections::HashMap;

use locci_secrets_core::{
    models::EnvBundle,
    repository::{ApiTokenRepository, SecretRepository},
};
use crate::{
    crypto::{decrypt, verify_token},
    state::SharedState,
};

pub fn router() -> Router<SharedState> {
    Router::new().route("/inject", get(inject))
}

#[derive(Deserialize)]
struct InjectQuery {
    env: Option<String>,
}

const PREFIX:     &str = "lsk_";
const LOOKUP_LEN: usize = 8;

async fn inject(
    State(s): State<SharedState>,
    headers: HeaderMap,
    Query(q): Query<InjectQuery>,
) -> Result<Json<EnvBundle>, (StatusCode, Json<serde_json::Value>)> {
    let err = |status: StatusCode, msg: &str| {
        (status, Json(serde_json::json!({ "error": msg })))
    };

    // ── 1. Extract bearer token ───────────────────────────────────────────────
    let raw_token = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .filter(|t| !t.is_empty())
        .ok_or_else(|| err(StatusCode::UNAUTHORIZED, "missing bearer token"))?;

    let env = q.env.unwrap_or_else(|| "production".into());

    // ── 2. Extract lookup_key prefix from token ───────────────────────────────
    let secret_part = raw_token
        .strip_prefix(PREFIX)
        .ok_or_else(|| err(StatusCode::UNAUTHORIZED, "invalid token format"))?;

    if secret_part.len() < LOOKUP_LEN {
        return Err(err(StatusCode::UNAUTHORIZED, "token too short"));
    }

    let lookup_key = &secret_part[..LOOKUP_LEN];

    // ── 3. Single indexed lookup ──────────────────────────────────────────────
    let token = s.tokens
        .get_by_lookup_key(lookup_key)
        .await
        .map_err(|_| err(StatusCode::UNAUTHORIZED, "invalid token"))?;

    // ── 4. Argon2 verify ──────────────────────────────────────────────────────
    if !verify_token(raw_token, &token.token_hash) {
        return Err(err(StatusCode::UNAUTHORIZED, "invalid token"));
    }

    // ── 5. Check expiry ───────────────────────────────────────────────────────
    if let Some(exp) = token.expires_at {
        if exp < chrono::Utc::now() {
            return Err(err(StatusCode::UNAUTHORIZED, "token has expired"));
        }
    }

    // ── 6. Check environment scope ────────────────────────────────────────────
    if token.environment != env && token.environment != "*" {
        return Err(err(StatusCode::FORBIDDEN, "token not authorized for this environment"));
    }

    // ── 7. Fetch and decrypt secrets ──────────────────────────────────────────
    let secrets = s.secrets
        .list(token.project_id, &env)
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()))?;

    let mut map = HashMap::new();
    for secret in secrets {
        match decrypt(&secret.encrypted_value, &s.master_key) {
            Ok(val) => { map.insert(secret.key, val); }
            Err(e)  => tracing::warn!("failed to decrypt {}: {}", secret.id, e),
        }
    }

    Ok(Json(EnvBundle {
        project_id:  token.project_id,
        environment: env,
        secrets:     map,
    }))
}