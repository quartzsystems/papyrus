// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Login, logout and the current session.

use axum::{
    extract::State,
    http::{StatusCode, header},
    response::{AppendHeaders, IntoResponse},
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::Json,
    session::{self, ClientIp, CurrentSession, SESSION_TTL},
    views::{PermissionView, UserView, permission_views},
};

/// Credentials for signing in.
#[derive(Deserialize, ToSchema)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

impl std::fmt::Debug for LoginRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoginRequest")
            .field("email", &self.email)
            .finish_non_exhaustive()
    }
}

/// The signed-in user and the CSRF token to send as `X-CSRF-Token` on every
/// mutating request.
#[derive(Debug, Serialize, ToSchema)]
pub struct SessionInfo {
    pub user: UserView,
    /// What the user may do: their role's permissions.
    pub permissions: Vec<PermissionView>,
    /// Works in every organization, directly or as an administrator.
    pub all_organizations: bool,
    pub csrf_token: String,
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
}

impl From<&db::sessions::ActiveSession> for SessionInfo {
    fn from(s: &db::sessions::ActiveSession) -> Self {
        Self {
            user: UserView::from(&s.user),
            permissions: permission_views(s.access.permissions),
            all_organizations: s.access.organizations.is_all(),
            csrf_token: s.csrf_token.clone(),
            expires_at: s.expires_at,
        }
    }
}

fn invalid_credentials() -> ApiError {
    ApiError::unauthorized_code(
        "invalid_credentials",
        "E-mail address or password is incorrect.",
    )
}

/// Sign in. Sets the session cookie.
#[utoipa::path(
    post,
    path = "/auth/login",
    tag = "auth",
    operation_id = "login",
    request_body = LoginRequest,
    responses(
        (status = OK, description = "Signed in; the session cookie is set", body = SessionInfo,
            headers(("set-cookie" = String, description = "papyrus_session cookie"))),
        (status = UNAUTHORIZED, description = "Wrong e-mail address or password",
            body = Problem, content_type = "application/problem+json"),
        (status = TOO_MANY_REQUESTS, description = "Too many failed attempts",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn login(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: axum::http::HeaderMap,
    Json(req): Json<LoginRequest>,
) -> ApiResult<impl IntoResponse> {
    if let Err(retry_after) = state.login_limiter.check(ip, &req.email) {
        return Err(ApiError::rate_limited(retry_after));
    }

    let creds = match model::Email::parse(&req.email) {
        Ok(email) => db::users::find_credentials(&state.pool, &email).await?,
        Err(_) => None,
    };

    let password = req.password.clone();
    let verified = match &creds {
        Some(c) => {
            let phc = c.password_hash.clone();
            tokio::task::spawn_blocking(move || authn::verify_password(&password, &phc))
                .await
                .map_err(ApiError::internal)?
        }
        None => {
            tokio::task::spawn_blocking(move || authn::dummy_verify(&password))
                .await
                .map_err(ApiError::internal)?;
            false
        }
    };

    let Some(creds) = creds.filter(|_| verified) else {
        state.login_limiter.record_failure(ip, &req.email);
        db::audit::record(
            &state.pool,
            &db::audit::Entry {
                actor_id: None,
                organization_id: None,
                action: "auth.login_failed",
                resource_type: "session",
                resource_id: None,
                ip,
                detail: serde_json::json!({ "email": req.email.trim().to_lowercase() }),
            },
        )
        .await?;
        return Err(invalid_credentials());
    };
    state.login_limiter.record_success(&req.email);

    let token = authn::SessionToken::generate().map_err(ApiError::internal)?;
    let csrf_token = authn::generate_csrf_token().map_err(ApiError::internal)?;
    let expires_at = OffsetDateTime::now_utc() + SESSION_TTL;
    let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.chars().take(512).collect::<String>());

    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let session_id = db::sessions::create(
        &mut *tx,
        &db::sessions::NewSession {
            token_hash: &token.hash,
            user_id: creds.user.id,
            csrf_token: &csrf_token,
            ip,
            user_agent: user_agent.as_deref(),
            expires_at,
        },
    )
    .await?;
    let user = creds.user;
    db::users::record_login(&mut *tx, user.id).await?;
    db::audit::record(
        &mut *tx,
        &db::audit::Entry {
            actor_id: Some(user.id),
            organization_id: None,
            action: "auth.login",
            resource_type: "session",
            resource_id: Some(session_id.as_uuid()),
            ip,
            detail: serde_json::json!({}),
        },
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    // Read back like any later request will, with the user's access.
    let active = db::sessions::find_active(&state.pool, &token.hash)
        .await?
        .ok_or_else(|| ApiError::internal("the new session is missing"))?;

    Ok((
        AppendHeaders([(header::SET_COOKIE, session::session_cookie(&token.secret)?)]),
        axum::Json(SessionInfo::from(&active)),
    ))
}

/// Sign out. Ends the session and clears the cookie.
#[utoipa::path(
    post,
    path = "/auth/logout",
    tag = "auth",
    operation_id = "logout",
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "Signed out"),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn logout(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
) -> ApiResult<impl IntoResponse> {
    current.authorize(
        authz::Action::SessionEnd,
        authz::Resource::Session {
            owner: current.user().id,
        },
    )?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    db::sessions::delete(&mut *tx, current.0.id).await?;
    db::audit::record(
        &mut *tx,
        &db::audit::Entry {
            actor_id: Some(current.user().id),
            organization_id: None,
            action: "auth.logout",
            resource_type: "session",
            resource_id: Some(current.0.id.as_uuid()),
            ip,
            detail: serde_json::json!({}),
        },
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((
        StatusCode::NO_CONTENT,
        AppendHeaders([(header::SET_COOKIE, session::clear_session_cookie())]),
    ))
}

/// The current user and session.
#[utoipa::path(
    get,
    path = "/me",
    tag = "auth",
    operation_id = "me",
    security(("session" = [])),
    responses(
        (status = OK, description = "The signed-in user", body = SessionInfo),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn me(current: CurrentSession) -> ApiResult<axum::Json<SessionInfo>> {
    current.authorize(
        authz::Action::SessionRead,
        authz::Resource::Session {
            owner: current.user().id,
        },
    )?;
    Ok(axum::Json(SessionInfo::from(&*current.0)))
}
