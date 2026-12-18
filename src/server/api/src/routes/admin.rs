// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Instance administration.

use axum::http::StatusCode;

use crate::{
    error::{ApiResult, Problem},
    session::CurrentSession,
};

/// Succeeds only for users who may use administration. The web UI hides the
/// Admin tab for everyone else, but this is the real gate.
#[utoipa::path(
    get,
    path = "/admin/ping",
    tag = "admin",
    operation_id = "adminPing",
    security(("session" = [])),
    responses(
        (status = NO_CONTENT, description = "The user may use administration"),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "The user may not use administration",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn ping(current: CurrentSession) -> ApiResult<StatusCode> {
    current.authorize(authz::Action::AdminAccess, authz::Resource::Instance)?;
    Ok(StatusCode::NO_CONTENT)
}
