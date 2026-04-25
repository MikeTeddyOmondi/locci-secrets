use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};
use uuid::Uuid;

use locci_secrets_core::{
    models::{ApiToken, ApiTokenCreated, CreateApiToken},
    repository::ApiTokenRepository,
};
use crate::{
    crypto::{generate_token, hash_token},
    error::{ApiResult, ApiError},
    state::SharedState,
};

pub fn router() -> Router<SharedState> {
    Router::new()
        .route("/projects/{project_id}/tokens",      get(list).post(create))
        .route("/projects/{project_id}/tokens/{id}", axum::routing::delete(remove))
}

async fn list(
    State(s): State<SharedState>,
    Path(project_id): Path<Uuid>,
) -> ApiResult<Json<Vec<ApiToken>>> {
    Ok(Json(s.tokens.list(project_id).await?))
}

async fn create(
    State(s): State<SharedState>,
    Path(project_id): Path<Uuid>,
    Json(mut body): Json<CreateApiToken>,
) -> ApiResult<(StatusCode, Json<ApiTokenCreated>)> {
    let (raw, lookup_key) = generate_token();
    let hash = hash_token(&raw).map_err(ApiError::from)?;
    body.project_id = project_id;
    let token = s.tokens.create(body, hash, lookup_key).await?;
    Ok((StatusCode::CREATED, Json(ApiTokenCreated { token, raw })))
}

async fn remove(
    State(s): State<SharedState>,
    Path((_, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    s.tokens.delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
