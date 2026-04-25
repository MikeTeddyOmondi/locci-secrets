use axum::{http::StatusCode, response::{IntoResponse, Response}, Json};
use serde_json::json;
use locci_secrets_core::error::SecretsError;

pub struct ApiError(pub SecretsError);

impl From<SecretsError> for ApiError {
    fn from(e: SecretsError) -> Self { Self(e) }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, msg) = match &self.0 {
            SecretsError::NotFound(m)   => (StatusCode::NOT_FOUND, m.clone()),
            SecretsError::Conflict(m)   => (StatusCode::CONFLICT, m.clone()),
            SecretsError::Unauthorized  => (StatusCode::UNAUTHORIZED, "unauthorized".into()),
            SecretsError::Validation(m) => (StatusCode::BAD_REQUEST, m.clone()),
            other                       => (StatusCode::INTERNAL_SERVER_ERROR, other.to_string()),
        };
        (status, Json(json!({ "error": msg }))).into_response()
    }
}

pub type ApiResult<T> = std::result::Result<T, ApiError>;
