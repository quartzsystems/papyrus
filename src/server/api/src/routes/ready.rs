// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use axum::{Json, extract::State};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
};

/// Readiness response.
#[derive(Debug, Serialize, ToSchema)]
pub struct Ready {
    /// Always `ready` on success.
    pub status: String,
    /// Latest applied migration.
    pub schema_version: i64,
}

/// Readiness: the database is reachable and its schema matches this binary.
#[utoipa::path(
    get,
    path = "/ready",
    tag = "system",
    operation_id = "ready",
    responses(
        (status = OK, description = "Ready to serve", body = Ready),
        (status = SERVICE_UNAVAILABLE, description = "Database unreachable or schema mismatch",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn ready(State(state): State<AppState>) -> ApiResult<Json<Ready>> {
    if let Err(e) = db::ping(&state.pool).await {
        tracing::warn!(error = %e, "readiness: database unreachable");
        return Err(ApiError::unavailable(
            "database_unavailable",
            "The database is unreachable.",
        ));
    }
    match db::migrate::status(&state.pool).await {
        Ok(db::SchemaStatus::UpToDate { version }) => Ok(Json(Ready {
            status: "ready".to_owned(),
            schema_version: version,
        })),
        Ok(other) => Err(ApiError::unavailable("schema_mismatch", other.to_string())),
        Err(e) => Err(ApiError::internal(e)),
    }
}
