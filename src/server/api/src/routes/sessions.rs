// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! One's own sessions: seeing where one is signed in, and ending the others.

use axum::{extract::State, http::StatusCode};
use model::{OffsetDateTime, SessionId};
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use authz::{Action, Resource};

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::Path,
    session::{ClientIp, CurrentSession},
};

/// One of your sessions.
#[derive(Debug, Serialize, ToSchema)]
pub struct SessionView {
    pub id: Uuid,
    /// When you signed in.
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    /// When it was last used, to the minute.
    #[serde(with = "time::serde::rfc3339")]
    pub last_seen_at: OffsetDateTime,
    /// The address it signed in from.
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    /// The session making this request.
    pub current: bool,
}

/// Your sessions that are still live, most recently used first.
#[utoipa::path(
    get,
    path = "/me/sessions",
    tag = "auth",
    operation_id = "listMySessions",
    security(("session" = [])),
    responses(
        (status = OK, description = "Your sessions", body = [SessionView]),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list_mine(
    State(state): State<AppState>,
    current: CurrentSession,
) -> ApiResult<axum::Json<Vec<SessionView>>> {
    current.authorize(
        Action::SessionRead,
        Resource::Session {
            owner: current.user().id,
        },
    )?;
    let sessions = db::sessions::list_for_user(&state.pool, current.user().id).await?;
    Ok(axum::Json(
        sessions
            .into_iter()
            .map(|s| SessionView {
                id: s.id.as_uuid(),
                created_at: s.created_at,
                last_seen_at: s.last_seen_at,
                ip: s.ip.map(|ip| ip.to_string()),
                user_agent: s.user_agent,
                current: s.id == current.0.id,
            })
            .collect(),
    ))
}

/// End one of your other sessions: that browser is signed out. To end this
/// one, sign out.
#[utoipa::path(
    delete,
    path = "/me/sessions/{id}",
    tag = "auth",
    operation_id = "revokeMySession",
    params(("id" = Uuid, Path, description = "Session id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "Ended"),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "You have no such session",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "This is the session making the request",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn revoke_mine(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let user = current.user().id;
    current.authorize(Action::SessionEnd, Resource::Session { owner: user })?;
    let id = SessionId::from_uuid(id);
    if id == current.0.id {
        return Err(ApiError::conflict(
            "current_session",
            "This is the session you are using: sign out instead.",
        ));
    }
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    // Someone else's session is not found, as one that does not exist.
    if !db::sessions::delete_owned(&mut *tx, id, user).await? {
        return Err(ApiError::not_found("You have no such session."));
    }
    db::audit::record(
        &mut *tx,
        &db::audit::Entry {
            actor_id: Some(user),
            organization_id: None,
            action: "auth.session_revoked",
            resource_type: "session",
            resource_id: Some(id.as_uuid()),
            ip,
            detail: serde_json::json!({}),
        },
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}
