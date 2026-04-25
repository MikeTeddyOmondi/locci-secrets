use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    crypto::{decrypt, encrypt},
    error::{ApiError, ApiResult},
    state::SharedState,
};
use locci_secrets_core::{
    models::{CreateSecret, SecretKind, SecretWithValue, UpdateSecret},
    repository::SecretRepository,
};

pub fn router() -> Router<SharedState> {
    Router::new()
        .route("/projects/{project_id}/secrets", get(list).post(create))
        .route(
            "/projects/{project_id}/secrets/{id}",
            get(get_one).put(update).delete(remove),
        )
}

#[derive(Deserialize)]
struct EnvQuery {
    env: Option<String>,
}

async fn list(
    State(s): State<SharedState>,
    Path(project_id): Path<Uuid>,
    Query(q): Query<EnvQuery>,
) -> ApiResult<Json<Vec<SecretWithValue>>> {
    let env = q.env.unwrap_or_else(|| "production".into());
    let secrets = s.secrets.list(project_id, &env).await?;

    let with_values = secrets
        .into_iter()
        .map(|secret| {
            let value = decrypt(&secret.encrypted_value, &s.master_key)
                .unwrap_or_else(|_| "[decryption failed]".into());
            SecretWithValue {
                id: secret.id,
                project_id: secret.project_id,
                environment: secret.environment,
                key: secret.key,
                value,
                kind: secret.kind,
                comment: secret.comment,
                created_at: secret.created_at,
                updated_at: secret.updated_at,
            }
        })
        .collect();

    Ok(Json(with_values))
}

async fn get_one(
    State(s): State<SharedState>,
    Path((_, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<SecretWithValue>> {
    let secret = s.secrets.get(id).await?;
    let value = decrypt(&secret.encrypted_value, &s.master_key).map_err(ApiError::from)?;
    Ok(Json(SecretWithValue {
        id: secret.id,
        project_id: secret.project_id,
        environment: secret.environment,
        key: secret.key,
        value,
        kind: secret.kind,
        comment: secret.comment,
        created_at: secret.created_at,
        updated_at: secret.updated_at,
    }))
}

#[derive(Deserialize)]
pub struct CreateSecretRequest {
    pub environment: String,
    pub key: String,
    pub value: String,
    pub kind: Option<SecretKind>,
    pub comment: Option<String>,
}

async fn create(
    State(s): State<SharedState>,
    Path(project_id): Path<Uuid>,
    Json(body): Json<CreateSecretRequest>,
) -> ApiResult<(StatusCode, Json<SecretWithValue>)> {
    let encrypted = encrypt(&body.value, &s.master_key).map_err(ApiError::from)?;
    let plaintext = body.value.clone();

    let secret = s
        .secrets
        .create(CreateSecret {
            project_id,
            environment: body.environment,
            key: body.key,
            value: encrypted,
            kind: body.kind.unwrap_or(SecretKind::Generic),
            comment: body.comment,
        })
        .await?;

    Ok((
        StatusCode::CREATED,
        Json(SecretWithValue {
            id: secret.id,
            project_id: secret.project_id,
            environment: secret.environment,
            key: secret.key,
            value: plaintext,
            kind: secret.kind,
            comment: secret.comment,
            created_at: secret.created_at,
            updated_at: secret.updated_at,
        }),
    ))
}

#[derive(Deserialize)]
pub struct UpdateSecretRequest {
    pub value: Option<String>,
    pub comment: Option<String>,
}

async fn update(
    State(s): State<SharedState>,
    Path((_, id)): Path<(Uuid, Uuid)>,
    Json(body): Json<UpdateSecretRequest>,
) -> ApiResult<Json<SecretWithValue>> {
    let (encrypted_value, plaintext) = if let Some(v) = body.value {
        let enc = encrypt(&v, &s.master_key).map_err(ApiError::from)?;
        (Some(enc), Some(v))
    } else {
        (None, None)
    };

    let secret = s
        .secrets
        .update(
            id,
            UpdateSecret {
                value: encrypted_value,
                comment: body.comment,
            },
        )
        .await?;

    let value = if let Some(p) = plaintext {
        p
    } else {
        decrypt(&secret.encrypted_value, &s.master_key).map_err(ApiError::from)?
    };

    Ok(Json(SecretWithValue {
        id: secret.id,
        project_id: secret.project_id,
        environment: secret.environment,
        key: secret.key,
        value,
        kind: secret.kind,
        comment: secret.comment,
        created_at: secret.created_at,
        updated_at: secret.updated_at,
    }))
}

async fn remove(
    State(s): State<SharedState>,
    Path((_, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    s.secrets.delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
