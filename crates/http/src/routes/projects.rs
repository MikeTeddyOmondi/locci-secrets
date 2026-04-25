use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};
use uuid::Uuid;

use crate::{error::ApiResult, state::SharedState};
use locci_secrets_core::{models::CreateProject, repository::ProjectRepository};

pub fn router() -> Router<SharedState> {
    Router::new()
        .route("/projects", get(list).post(create))
        .route("/projects/{id}", get(get_one).delete(remove))
}

async fn list(State(s): State<SharedState>) -> ApiResult<Json<Vec<locci_secrets_core::Project>>> {
    Ok(Json(s.projects.list().await?))
}

async fn get_one(
    State(s): State<SharedState>,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<locci_secrets_core::Project>> {
    Ok(Json(s.projects.get(id).await?))
}

async fn create(
    State(s): State<SharedState>,
    Json(body): Json<CreateProject>,
) -> ApiResult<(StatusCode, Json<locci_secrets_core::Project>)> {
    let p = s.projects.create(body).await?;
    Ok((StatusCode::CREATED, Json(p)))
}

async fn remove(State(s): State<SharedState>, Path(id): Path<Uuid>) -> ApiResult<StatusCode> {
    s.projects.delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
