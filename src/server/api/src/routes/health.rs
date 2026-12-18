// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use axum::Json;
use serde::Serialize;
use utoipa::ToSchema;

/// Liveness response. Says nothing about the build: signed-in users find the
/// version in `GET /me`, operators in `papyrus --version`.
#[derive(Debug, Serialize, ToSchema)]
pub struct Health {
    /// Always `ok` when the process is serving requests.
    pub status: String,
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
    })
}
