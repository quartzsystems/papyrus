// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use axum::Json;
use serde::Serialize;
use utoipa::ToSchema;

/// Liveness response.
#[derive(Debug, Serialize, ToSchema)]
pub struct Health {
    /// Always `ok` when the process is serving requests.
    pub status: String,
    /// Product version.
    pub version: String,
    /// Build identifier.
    pub build_id: String,
}

/// Liveness: the process is up. Does not touch the database.
#[utoipa::path(
    get,
    path = "/health",
    tag = "system",
    operation_id = "health",
    responses((status = OK, description = "The server is running", body = Health))
)]
pub async fn health() -> Json<Health> {
    Json(Health {
        status: "ok".to_owned(),
        version: release::VERSION.to_owned(),
        build_id: release::BUILD_ID.to_owned(),
    })
}
