use axum::{
    body::Body,
    extract::State,
    http::{Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};

use crate::{crypto::verify_token, state::SharedState};

// Token format: lsk_<8-char lookup_key><32-char secret>
// e.g.         lsk_abcd1234<...rest...>
//                   ^^^^^^^^ this is lookup_key stored plaintext in db
const PREFIX:      &str = "lsk_";
const LOOKUP_LEN:  usize = 8;

pub async fn require_auth(
    State(s): State<SharedState>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let token = match extract_bearer(request.headers()) {
        Some(t) => t,
        None    => return unauthorized("missing or empty bearer token"),
    };

    match verify(token, &s).await {
        Ok(())  => next.run(request).await,
        Err(e)  => unauthorized(&e),
    }
}

async fn verify(raw: &str, s: &SharedState) -> Result<(), String> {
    use locci_secrets_core::repository::ApiTokenRepository;

    // 1. Extract the lookup_key prefix from the raw token
    let secret_part = raw
        .strip_prefix(PREFIX)
        .ok_or_else(|| "invalid token format".to_string())?;

    if secret_part.len() < LOOKUP_LEN {
        return Err("token too short".into());
    }

    let lookup_key = &secret_part[..LOOKUP_LEN];

    // 2. Single indexed DB lookup — O(1)
    let token = s.tokens
        .get_by_lookup_key(lookup_key)
        .await
        .map_err(|_| "invalid token".to_string())?;

    // 3. Check expiry
    if let Some(exp) = token.expires_at {
        if exp < chrono::Utc::now() {
            return Err("token has expired".into());
        }
    }

    // 4. Argon2 verify — exactly one call
    if !verify_token(raw, &token.token_hash) {
        return Err("invalid token".into());
    }

    Ok(())
}

fn extract_bearer(headers: &axum::http::HeaderMap) -> Option<&str> {
    headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .filter(|t| !t.is_empty())
}

fn unauthorized(msg: &str) -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({ "error": msg })),
    )
    .into_response()
}