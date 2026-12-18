// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Login, logout and the current session.

use std::net::IpAddr;

use axum::{
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{AppendHeaders, IntoResponse, Response},
};
use model::UserId;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::Json,
    hashing,
    session::{self, ClientIp, CurrentSession, MFA_CHALLENGE_TTL, SESSION_TTL},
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
        // Neither field: a password typed into the e-mail field must not
        // reach a log either.
        f.debug_struct("LoginRequest").finish_non_exhaustive()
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
    /// The instance requires a second factor and this user has none yet. Until
    /// they set one up, only `GET /me`, `GET /me/mfa`, the enrollment steps
    /// and signing out work; everything else is `403 mfa_enrollment_required`.
    pub mfa_enrollment_required: bool,
    /// The password was set by someone else. Until the user chooses their
    /// own at `POST /me/password`, only `GET /me`, `GET /password-policy`,
    /// that change and signing out work; everything else is
    /// `403 password_change_required`. It comes before MFA enrollment.
    pub password_change_required: bool,
    /// The product version this instance runs.
    pub version: String,
    /// The build identifier.
    pub build_id: String,
}

impl From<&db::sessions::ActiveSession> for SessionInfo {
    fn from(s: &db::sessions::ActiveSession) -> Self {
        Self {
            user: UserView::from(&s.user),
            permissions: permission_views(s.access.permissions),
            all_organizations: s.access.organizations.is_all(),
            csrf_token: s.csrf_token.clone(),
            expires_at: s.expires_at,
            mfa_enrollment_required: s.mfa_enrollment_required(),
            password_change_required: s.password_change_required,
            version: release::VERSION.to_owned(),
            build_id: release::BUILD_ID.to_owned(),
        }
    }
}

/// A second factor that finishes signing in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MfaMethod {
    /// A six-digit code from the authenticator app.
    Totp,
    /// One of the single-use recovery codes.
    RecoveryCode,
}

/// The password was right; the second factor comes next, at
/// `POST /auth/mfa/verify` with the `__Secure-papyrus_mfa` cookie this response set.
#[derive(Debug, Serialize, ToSchema)]
pub struct MfaChallenge {
    /// Always true.
    pub mfa_required: bool,
    pub methods: Vec<MfaMethod>,
    /// After this, sign in with the password again.
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
}

pub(crate) fn invalid_credentials() -> ApiError {
    ApiError::unauthorized_code(
        "invalid_credentials",
        "E-mail address or password is incorrect.",
    )
}

/// Sign in. Without a second factor this sets the session cookie. With one,
/// it answers 202 and sets the `__Secure-papyrus_mfa` cookie instead: finish with
/// `POST /auth/mfa/verify`.
#[utoipa::path(
    post,
    path = "/auth/login",
    tag = "auth",
    operation_id = "login",
    request_body = LoginRequest,
    responses(
        (status = OK, description = "Signed in; the session cookie is set", body = SessionInfo,
            headers(("set-cookie" = String, description = "__Host-papyrus_session cookie"))),
        (status = ACCEPTED, description = "The password is right; a second factor is needed. No session yet",
            body = MfaChallenge,
            headers(("set-cookie" = String, description = "__Secure-papyrus_mfa cookie"))),
        (status = UNAUTHORIZED, description = "Wrong e-mail address or password",
            body = Problem, content_type = "application/problem+json"),
        (status = TOO_MANY_REQUESTS, description = "Too many attempts",
            body = Problem, content_type = "application/problem+json"),
        (status = SERVICE_UNAVAILABLE, description = "Too many sign-ins at once (busy); try again after Retry-After",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn login(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> ApiResult<Response> {
    let email = model::Email::parse(&req.email).ok();
    // Out of bounds: no lookup, no hashing, only the failure row.
    if req.email.len() > MAX_EMAIL_BYTES || req.password.len() > authn::MAX_PASSWORD_BYTES {
        record_login_failure(&state, ip, email.as_ref()).await?;
        return Err(invalid_credentials());
    }
    // Counted now, before any hashing; given back if the password is right.
    let attempt = state
        .login_limiter
        .attempt(ip, &req.email)
        .map_err(ApiError::rate_limited)?;

    let creds = match &email {
        Some(email) => db::users::find_credentials(&state.pool, email).await?,
        None => None,
    };

    let password = req.password.clone();
    let verified = match &creds {
        Some(c) => hashing::verify(&state, password, c.password_hash.clone()).await?,
        None => {
            hashing::dummy_verify(&state, password).await?;
            false
        }
    };

    // An expired temporary password is as good as a wrong one.
    let now = OffsetDateTime::now_utc();
    let Some(creds) = creds.filter(|c| verified && !c.password_expired(now)) else {
        record_login_failure(&state, ip, email.as_ref()).await?;
        return Err(invalid_credentials());
    };
    state.login_limiter.succeeded(attempt);
    let user = creds.user;
    let user_agent = user_agent(&headers);
    if user.mfa_enabled {
        return mfa_challenge(&state, &user, ip, user_agent.as_deref()).await;
    }

    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let token = create_session(
        &mut tx,
        user.id,
        ip,
        user_agent.as_deref(),
        serde_json::json!({}),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    let (cookie, info) = signed_in(&state, &token).await?;
    Ok((
        AppendHeaders([(header::SET_COOKIE, cookie)]),
        axum::Json(info),
    )
        .into_response())
}

/// The longest e-mail address a login may carry, in bytes (RFC 5321).
pub const MAX_EMAIL_BYTES: usize = 254;

/// Writes `auth.login_failed`. The address is logged only when it is one:
/// anything else may be a password typed into the wrong field.
async fn record_login_failure(
    state: &AppState,
    ip: Option<IpAddr>,
    email: Option<&model::Email>,
) -> ApiResult<()> {
    let detail = match email {
        Some(email) => serde_json::json!({ "email": email.as_str() }),
        None => serde_json::json!({ "email": null, "malformed": true }),
    };
    db::audit::record(
        &state.pool,
        &db::audit::Entry {
            actor_id: None,
            organization_id: None,
            action: "auth.login_failed",
            resource_type: "session",
            resource_id: None,
            ip,
            detail,
        },
    )
    .await?;
    Ok(())
}

/// The `User-Agent` header, shortened for storage.
pub(crate) fn user_agent(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.chars().take(512).collect::<String>())
}

/// Starts the second step of signing in: a challenge row and its cookie.
async fn mfa_challenge(
    state: &AppState,
    user: &model::User,
    ip: Option<IpAddr>,
    user_agent: Option<&str>,
) -> ApiResult<Response> {
    let token = authn::SessionToken::generate().map_err(ApiError::internal)?;
    let expires_at = OffsetDateTime::now_utc() + MFA_CHALLENGE_TTL;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let id = db::mfa::create_challenge(
        &mut tx,
        &db::mfa::NewChallenge {
            token_hash: &token.hash,
            user_id: user.id,
            ip,
            user_agent,
            expires_at,
        },
    )
    .await?;
    db::audit::record(
        &mut *tx,
        &db::audit::Entry {
            actor_id: Some(user.id),
            organization_id: None,
            action: "auth.mfa_challenge",
            resource_type: "login_challenge",
            resource_id: Some(id),
            ip,
            detail: serde_json::json!({}),
        },
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((
        StatusCode::ACCEPTED,
        AppendHeaders([(header::SET_COOKIE, session::mfa_cookie(&token.secret)?)]),
        axum::Json(MfaChallenge {
            mfa_required: true,
            methods: vec![MfaMethod::Totp, MfaMethod::RecoveryCode],
            expires_at,
        }),
    )
        .into_response())
}

/// Creates a session for a user who has proved who they are, records the
/// sign-in and writes `auth.login` with `detail`, all in `tx`. The one place
/// sessions begin: after the password alone, or after the second factor.
pub(crate) async fn create_session(
    tx: &mut db::PgConnection,
    user: UserId,
    ip: Option<IpAddr>,
    user_agent: Option<&str>,
    detail: serde_json::Value,
) -> ApiResult<authn::SessionToken> {
    let token = authn::SessionToken::generate().map_err(ApiError::internal)?;
    let csrf_token = authn::generate_csrf_token().map_err(ApiError::internal)?;
    let expires_at = OffsetDateTime::now_utc() + SESSION_TTL;
    let session_id = db::sessions::create(
        &mut *tx,
        &db::sessions::NewSession {
            token_hash: &token.hash,
            user_id: user,
            csrf_token: &csrf_token,
            ip,
            user_agent,
            expires_at,
        },
    )
    .await?;
    db::users::record_login(&mut *tx, user).await?;
    db::audit::record(
        &mut *tx,
        &db::audit::Entry {
            actor_id: Some(user),
            organization_id: None,
            action: "auth.login",
            resource_type: "session",
            resource_id: Some(session_id.as_uuid()),
            ip,
            detail,
        },
    )
    .await?;
    Ok(token)
}

/// After [`create_session`] is committed: the session cookie, and the session
/// read back like any later request will see it.
pub(crate) async fn signed_in(
    state: &AppState,
    token: &authn::SessionToken,
) -> ApiResult<(HeaderValue, SessionInfo)> {
    let active = db::sessions::find_active(&state.pool, &token.hash)
        .await?
        .ok_or_else(|| ApiError::internal("the new session is missing"))?;
    Ok((
        session::session_cookie(&token.secret)?,
        SessionInfo::from(&active),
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
        AppendHeaders([
            (header::SET_COOKIE, session::clear_session_cookie()),
            (header::SET_COOKIE, session::clear_legacy_session_cookie()),
        ]),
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
