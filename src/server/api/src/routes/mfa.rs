// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The second sign-in factor: setting it up and turning it off for oneself,
//! finishing a sign-in with it, and an administrator's reset.
//!
//! Secrets, codes and `otpauth` URIs never reach the audit log, a trace, an
//! error message or a `Debug` output.

use std::net::IpAddr;

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{AppendHeaders, IntoResponse, Response},
};
use model::{User, UserId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use authn::{recovery, totp};
use authz::{Action, Resource};

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::{Json, Path},
    routes::auth::{self, SessionInfo},
    session::{self, ClientIp, CurrentSession},
};

/// Shown by authenticator apps above the account.
pub const ISSUER: &str = "Papyrus";
/// Wrong codes after which a sign-in challenge ends.
pub const CHALLENGE_ATTEMPTS: i32 = 5;

/// Your second factor.
#[derive(Debug, Serialize, ToSchema)]
pub struct MfaStatus {
    /// You sign in with an authenticator app.
    pub totp_enabled: bool,
    /// When you set it up; null when off.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub enabled_at: Option<OffsetDateTime>,
    /// Unused recovery codes; 0 when off.
    pub recovery_codes_remaining: i64,
    /// A second factor is required of you: by the instance setting or by an
    /// administrator for your account. You cannot turn it off.
    pub required: bool,
}

/// A secret to add to an authenticator app. Confirm it with a code before
/// `expires_at`, or start again.
#[derive(Serialize, ToSchema)]
pub struct TotpEnrollment {
    /// Base32, for typing into the app.
    pub secret: String,
    /// For a QR code the app can scan.
    pub otpauth_uri: String,
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
}

impl std::fmt::Debug for TotpEnrollment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TotpEnrollment")
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}

/// Ten single-use codes, each good for one sign-in without the app. Shown
/// only now; store them somewhere safe.
#[derive(Serialize, ToSchema)]
pub struct RecoveryCodes {
    pub recovery_codes: Vec<String>,
}

impl std::fmt::Debug for RecoveryCodes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecoveryCodes")
            .field("count", &self.recovery_codes.len())
            .finish()
    }
}

/// Your current password, to start setting up an authenticator.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EnrollRequest {
    pub password: String,
}

impl std::fmt::Debug for EnrollRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EnrollRequest").finish_non_exhaustive()
    }
}

/// A code from the authenticator app being set up.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ConfirmRequest {
    /// Six digits; spaces are ignored.
    pub code: String,
}

impl std::fmt::Debug for ConfirmRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConfirmRequest").finish_non_exhaustive()
    }
}

/// Your current password and a code: from the app, or a recovery code.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ReauthRequest {
    pub password: String,
    /// Six digits from the app, or a recovery code.
    pub code: String,
}

impl std::fmt::Debug for ReauthRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReauthRequest").finish_non_exhaustive()
    }
}

/// The second factor that finishes signing in: exactly one of the two.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct VerifyRequest {
    /// Six digits from the authenticator app.
    #[serde(default)]
    pub code: Option<String>,
    /// One of the recovery codes; it is used up.
    #[serde(default)]
    pub recovery_code: Option<String>,
}

impl std::fmt::Debug for VerifyRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VerifyRequest")
            .field("code", &self.code.as_ref().map(|_| ".."))
            .field("recovery_code", &self.recovery_code.as_ref().map(|_| ".."))
            .finish()
    }
}

fn now_unix() -> u64 {
    u64::try_from(OffsetDateTime::now_utc().unix_timestamp()).unwrap_or(0)
}

fn invalid_code() -> ApiError {
    ApiError::new(
        StatusCode::UNPROCESSABLE_ENTITY,
        "mfa_invalid_code",
        "The code is not correct.",
    )
}

fn challenge_expired() -> ApiError {
    ApiError::unauthorized_code(
        "mfa_challenge_expired",
        "The sign-in has expired. Enter your password again.",
    )
}

fn not_enabled() -> ApiError {
    ApiError::conflict(
        "mfa_not_enabled",
        "Two-factor authentication is not turned on.",
    )
}

fn locked(until: OffsetDateTime) -> ApiError {
    let secs = (until - OffsetDateTime::now_utc()).whole_seconds();
    ApiError::rate_limited(u64::try_from(secs).unwrap_or(1))
}

/// The audit entry for an action on one's own second factor.
fn audit<'a>(
    user: UserId,
    ip: Option<IpAddr>,
    action: &'a str,
    detail: serde_json::Value,
) -> db::audit::Entry<'a> {
    db::audit::Entry {
        actor_id: Some(user),
        organization_id: None,
        action,
        resource_type: "user",
        resource_id: Some(user.as_uuid()),
        ip,
        detail,
    }
}

/// Opens a user's sealed TOTP secret.
fn open_secret(state: &AppState, user: UserId, row: &db::mfa::Totp) -> ApiResult<totp::Secret> {
    state
        .auth_key
        .open(&row.secret_sealed, user.as_uuid().as_bytes())
        .map(|bytes| totp::Secret::from_bytes(&bytes))
        .map_err(|_| ApiError::internal("a TOTP secret does not open with the auth key"))
}

/// Checks the current password again, as login does, counting a wrong one.
async fn check_password(
    state: &AppState,
    ip: Option<IpAddr>,
    user: &User,
    password: String,
) -> ApiResult<()> {
    let email = user.email.as_str();
    if let Err(retry_after) = state.login_limiter.check(ip, email) {
        return Err(ApiError::rate_limited(retry_after));
    }
    let creds = db::users::find_credentials(&state.pool, &user.email)
        .await?
        .ok_or_else(auth::invalid_credentials)?;
    let phc = creds.password_hash;
    let verified = tokio::task::spawn_blocking(move || authn::verify_password(&password, &phc))
        .await
        .map_err(ApiError::internal)?;
    if verified {
        Ok(())
    } else {
        state.login_limiter.record_failure(ip, email);
        Err(auth::invalid_credentials())
    }
}

/// A second factor that matched, before it is used up.
#[derive(Clone, Copy)]
enum Factor {
    Totp(u64),
    Recovery([u8; 32]),
}

impl Factor {
    fn method(self) -> &'static str {
        match self {
            Self::Totp(_) => "totp",
            Self::Recovery(_) => "recovery_code",
        }
    }
}

fn step_i64(step: u64) -> ApiResult<i64> {
    i64::try_from(step).map_err(ApiError::internal)
}

/// A TOTP code that matches, or else a recovery code that could be one.
fn match_either(secret: &totp::Secret, row: &db::mfa::Totp, code: &str) -> Option<Factor> {
    let last = row.last_used_step.and_then(|s| u64::try_from(s).ok());
    totp::verify(secret, code, now_unix(), last)
        .map(Factor::Totp)
        .or_else(|| recovery::normalize(code).map(|n| Factor::Recovery(recovery::hash(&n))))
}

/// Uses up a matched factor in `tx`. `false` if it was a replayed step or not
/// one of the user's unused recovery codes.
async fn consume(tx: &mut db::PgConnection, user: UserId, factor: Factor) -> ApiResult<bool> {
    Ok(match factor {
        Factor::Totp(step) => db::mfa::accept_step(&mut *tx, user, step_i64(step)?).await?,
        Factor::Recovery(hash) => {
            let used = db::mfa::use_recovery_code(&mut *tx, user, &hash).await?;
            if used {
                db::mfa::clear_failures(&mut *tx, user).await?;
            }
            used
        }
    })
}

/// Checks and uses up a code for a signed-in user's sensitive change. A wrong
/// one counts towards the lock, as at sign-in.
async fn reauthenticate(
    state: &AppState,
    tx: &mut db::PgConnection,
    user: UserId,
    row: &db::mfa::Totp,
    code: &str,
) -> ApiResult<Factor> {
    if let Some(until) = row.locked_until(OffsetDateTime::now_utc()) {
        return Err(locked(until));
    }
    let secret = open_secret(state, user, row)?;
    if let Some(factor) = match_either(&secret, row, code)
        && consume(tx, user, factor).await?
    {
        return Ok(factor);
    }
    db::mfa::record_failure(&state.pool, user).await?;
    Err(invalid_code())
}

fn recovery_codes(conn_codes: Vec<recovery::Code>) -> (RecoveryCodes, Vec<[u8; 32]>) {
    let hashes = conn_codes.iter().map(|(_, h)| *h).collect();
    let shown = conn_codes
        .into_iter()
        .map(|(display, _)| display.as_str().to_owned())
        .collect();
    (
        RecoveryCodes {
            recovery_codes: shown,
        },
        hashes,
    )
}

/// Your second factor.
#[utoipa::path(
    get,
    path = "/me/mfa",
    tag = "mfa",
    operation_id = "getMyMfa",
    security(("session" = [])),
    responses(
        (status = OK, description = "Your second factor", body = MfaStatus),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn status(
    State(state): State<AppState>,
    current: CurrentSession,
) -> ApiResult<axum::Json<MfaStatus>> {
    let me = current.user().id;
    current.authorize(Action::MfaRead, Resource::User(me))?;
    let row = db::mfa::totp(&state.pool, me).await?;
    let enabled_at = row.and_then(|r| r.confirmed_at);
    let remaining = match enabled_at {
        Some(_) => db::mfa::recovery_codes_remaining(&state.pool, me).await?,
        None => 0,
    };
    Ok(axum::Json(MfaStatus {
        totp_enabled: enabled_at.is_some(),
        enabled_at,
        recovery_codes_remaining: remaining,
        required: current.0.require_mfa,
    }))
}

/// Start setting up an authenticator app. Returns a new secret; it takes
/// effect once a code from the app confirms it (`POST /me/mfa/totp/confirm`).
/// Starting again replaces a secret that was not confirmed.
#[utoipa::path(
    post,
    path = "/me/mfa/totp/enroll",
    tag = "mfa",
    operation_id = "enrollTotp",
    request_body = EnrollRequest,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "The secret to add to the app", body = TotpEnrollment),
        (status = UNAUTHORIZED, description = "Wrong password, or no valid session",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Two-factor authentication is already on (mfa_already_enabled)",
            body = Problem, content_type = "application/problem+json"),
        (status = TOO_MANY_REQUESTS, description = "Too many wrong passwords",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn enroll(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Json(body): Json<EnrollRequest>,
) -> ApiResult<axum::Json<TotpEnrollment>> {
    let user = current.user().clone();
    current.authorize(Action::MfaManage, Resource::User(user.id))?;
    check_password(&state, ip, &user, body.password).await?;
    let already = || {
        ApiError::conflict(
            "mfa_already_enabled",
            "Two-factor authentication is already on.",
        )
    };
    if db::mfa::totp(&state.pool, user.id)
        .await?
        .is_some_and(|r| r.is_confirmed())
    {
        return Err(already());
    }

    let secret = totp::Secret::generate().map_err(ApiError::internal)?;
    let sealed = state
        .auth_key
        .seal(secret.as_bytes(), user.id.as_uuid().as_bytes())
        .map_err(ApiError::internal)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    if !db::mfa::start_enrollment(&mut *tx, user.id, &sealed).await? {
        return Err(already());
    }
    db::audit::record(
        &mut *tx,
        &audit(
            user.id,
            ip,
            "mfa.totp_enroll_started",
            serde_json::json!({}),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(TotpEnrollment {
        secret: secret.to_base32().as_str().to_owned(),
        otpauth_uri: totp::otpauth_uri(&secret, ISSUER, user.email.as_str())
            .as_str()
            .to_owned(),
        expires_at: OffsetDateTime::now_utc()
            + time::Duration::minutes(i64::from(db::mfa::ENROLLMENT_TTL_MINUTES)),
    }))
}

/// Finish setting up the authenticator with a code from it. Turns two-factor
/// authentication on, signs you out everywhere else, and returns your
/// recovery codes: the only time they are shown.
#[utoipa::path(
    post,
    path = "/me/mfa/totp/confirm",
    tag = "mfa",
    operation_id = "confirmTotp",
    request_body = ConfirmRequest,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "On; your recovery codes", body = RecoveryCodes),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Nothing to confirm, or it took too long (mfa_no_pending_enrollment)",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "The code is not correct (mfa_invalid_code)",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn confirm(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Json(body): Json<ConfirmRequest>,
) -> ApiResult<axum::Json<RecoveryCodes>> {
    let me = current.user().id;
    current.authorize(Action::MfaManage, Resource::User(me))?;
    let no_pending = || {
        ApiError::conflict(
            "mfa_no_pending_enrollment",
            "There is no setup to confirm, or it took too long. Start again.",
        )
    };
    let row = db::mfa::totp(&state.pool, me)
        .await?
        .filter(db::mfa::Totp::is_pending)
        .ok_or_else(no_pending)?;
    let secret = open_secret(&state, me, &row)?;
    let step = totp::verify(&secret, &body.code, now_unix(), None).ok_or_else(invalid_code)?;

    let (shown, hashes) = recovery_codes(recovery::generate_set().map_err(ApiError::internal)?);
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    if !db::mfa::confirm(&mut *tx, me, step_i64(step)?).await? {
        return Err(no_pending());
    }
    db::mfa::replace_recovery_codes(&mut tx, me, &hashes).await?;
    let ended = db::sessions::delete_others(&mut *tx, me, current.0.id).await?;
    db::mfa::delete_challenges_for_user(&mut *tx, me).await?;
    db::audit::record(
        &mut *tx,
        &audit(
            me,
            ip,
            "mfa.totp_enabled",
            serde_json::json!({ "other_sessions_ended": ended }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(shown))
}

/// Turn two-factor authentication off. Needs your password and a code from
/// the app or a recovery code. Refused while it is required of you.
#[utoipa::path(
    post,
    path = "/me/mfa/totp/disable",
    tag = "mfa",
    operation_id = "disableTotp",
    request_body = ReauthRequest,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "Off; the recovery codes are gone"),
        (status = UNAUTHORIZED, description = "Wrong password, or no valid session",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "It is not on (mfa_not_enabled), or it is required of you (mfa_required_by_policy)",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "The code is not correct (mfa_invalid_code)",
            body = Problem, content_type = "application/problem+json"),
        (status = TOO_MANY_REQUESTS, description = "Too many wrong passwords or codes",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn disable(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Json(body): Json<ReauthRequest>,
) -> ApiResult<StatusCode> {
    let user = current.user().clone();
    current.authorize(Action::MfaManage, Resource::User(user.id))?;
    let row = db::mfa::totp(&state.pool, user.id)
        .await?
        .filter(db::mfa::Totp::is_confirmed)
        .ok_or_else(not_enabled)?;
    // Required by the instance or for this account (read with the session).
    if current.0.require_mfa {
        return Err(ApiError::conflict(
            "mfa_required_by_policy",
            "Two-factor authentication is required for your account.",
        ));
    }
    check_password(&state, ip, &user, body.password).await?;

    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let factor = reauthenticate(&state, &mut tx, user.id, &row, &body.code).await?;
    db::mfa::remove_all(&mut tx, user.id).await?;
    db::audit::record(
        &mut *tx,
        &audit(
            user.id,
            ip,
            "mfa.totp_disabled",
            serde_json::json!({ "with": factor.method() }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Replace your recovery codes with ten new ones. Needs your password and a
/// code from the app or a recovery code.
#[utoipa::path(
    post,
    path = "/me/mfa/recovery-codes",
    tag = "mfa",
    operation_id = "regenerateRecoveryCodes",
    request_body = ReauthRequest,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "The new codes; the old ones no longer work", body = RecoveryCodes),
        (status = UNAUTHORIZED, description = "Wrong password, or no valid session",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Two-factor authentication is not on (mfa_not_enabled)",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "The code is not correct (mfa_invalid_code)",
            body = Problem, content_type = "application/problem+json"),
        (status = TOO_MANY_REQUESTS, description = "Too many wrong passwords or codes",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn regenerate_recovery_codes(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Json(body): Json<ReauthRequest>,
) -> ApiResult<axum::Json<RecoveryCodes>> {
    let user = current.user().clone();
    current.authorize(Action::MfaManage, Resource::User(user.id))?;
    let row = db::mfa::totp(&state.pool, user.id)
        .await?
        .filter(db::mfa::Totp::is_confirmed)
        .ok_or_else(not_enabled)?;
    check_password(&state, ip, &user, body.password).await?;

    let (shown, hashes) = recovery_codes(recovery::generate_set().map_err(ApiError::internal)?);
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let factor = reauthenticate(&state, &mut tx, user.id, &row, &body.code).await?;
    db::mfa::replace_recovery_codes(&mut tx, user.id, &hashes).await?;
    db::audit::record(
        &mut *tx,
        &audit(
            user.id,
            ip,
            "mfa.recovery_codes_regenerated",
            serde_json::json!({ "with": factor.method() }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(shown))
}

/// Finish signing in with the second factor, after `POST /auth/login`
/// answered 202. Needs the `__Secure-papyrus_mfa` cookie that response set. Sets the
/// session cookie, like a sign-in without a second factor.
#[utoipa::path(
    post,
    path = "/auth/mfa/verify",
    tag = "auth",
    operation_id = "verifyMfa",
    request_body = VerifyRequest,
    responses(
        (status = OK, description = "Signed in; the session cookie is set", body = SessionInfo,
            headers(("set-cookie" = String, description = "__Host-__Host-papyrus_session cookie; __Secure-papyrus_mfa is cleared"))),
        (status = BAD_REQUEST, description = "Not exactly one of code and recovery_code",
            body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, description = "Wrong code (mfa_invalid_code), or the sign-in is missing or expired (mfa_challenge_expired)",
            body = Problem, content_type = "application/problem+json"),
        (status = TOO_MANY_REQUESTS, description = "Too many wrong codes; code entry is locked for a while",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn verify(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Json(body): Json<VerifyRequest>,
) -> ApiResult<Response> {
    enum Input {
        Totp(String),
        Recovery(String),
    }
    let input = match (body.code, body.recovery_code) {
        (Some(code), None) => Input::Totp(code),
        (None, Some(code)) => Input::Recovery(code),
        _ => {
            return Err(ApiError::bad_request(
                "Send exactly one of code and recovery_code.",
            ));
        }
    };
    let token = session::cookie(&headers, session::MFA_COOKIE).ok_or_else(challenge_expired)?;
    let challenge = db::mfa::find_challenge(&state.pool, &authn::hash_session_token(token))
        .await?
        .ok_or_else(challenge_expired)?;
    let user = db::users::get(&state.pool, challenge.user_id).await?;
    let email = user.email.as_str();
    if let Err(retry_after) = state.login_limiter.check(ip, email) {
        return Err(ApiError::rate_limited(retry_after));
    }
    let Some(row) = db::mfa::totp(&state.pool, user.id)
        .await?
        .filter(db::mfa::Totp::is_confirmed)
    else {
        // MFA was turned off (reset) since the password was checked.
        db::mfa::delete_challenge(&state.pool, challenge.id).await?;
        return Err(challenge_expired());
    };
    if let Some(until) = row.locked_until(OffsetDateTime::now_utc()) {
        return Err(locked(until));
    }

    let factor = match &input {
        Input::Totp(code) => {
            let secret = open_secret(&state, user.id, &row)?;
            let last = row.last_used_step.and_then(|s| u64::try_from(s).ok());
            totp::verify(&secret, code, now_unix(), last).map(Factor::Totp)
        }
        Input::Recovery(code) => {
            recovery::normalize(code).map(|n| Factor::Recovery(recovery::hash(&n)))
        }
    };
    if let Some(factor) = factor {
        let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
        if consume(&mut tx, user.id, factor).await? {
            if let Factor::Recovery(_) = factor {
                db::audit::record(
                    &mut *tx,
                    &audit(user.id, ip, "mfa.recovery_code_used", serde_json::json!({})),
                )
                .await?;
            }
            db::mfa::delete_challenge(&mut *tx, challenge.id).await?;
            let user_agent = auth::user_agent(&headers);
            let token = auth::create_session(
                &mut tx,
                user.id,
                ip,
                user_agent.as_deref(),
                serde_json::json!({ "mfa": factor.method() }),
            )
            .await?;
            tx.commit().await.map_err(ApiError::internal)?;
            state.login_limiter.record_success(email);
            let (cookie, info) = auth::signed_in(&state, &token).await?;
            return Ok((
                AppendHeaders([
                    (header::SET_COOKIE, cookie),
                    (header::SET_COOKIE, session::clear_mfa_cookie()),
                ]),
                axum::Json(info),
            )
                .into_response());
        }
    }

    // A wrong code, whichever kind: the same answer either way.
    let method = match input {
        Input::Totp(_) => "totp",
        Input::Recovery(_) => "recovery_code",
    };
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let attempts = db::mfa::count_challenge_attempt(&mut *tx, challenge.id).await?;
    let challenge_ended = attempts >= CHALLENGE_ATTEMPTS;
    if challenge_ended {
        db::mfa::delete_challenge(&mut *tx, challenge.id).await?;
    }
    let lock = db::mfa::record_failure(&mut *tx, user.id).await?;
    db::audit::record(
        &mut *tx,
        &db::audit::Entry {
            actor_id: Some(user.id),
            organization_id: None,
            action: "auth.mfa_failed",
            resource_type: "login_challenge",
            resource_id: Some(challenge.id),
            ip,
            detail: serde_json::json!({
                "method": method,
                "attempts": attempts,
                "challenge_ended": challenge_ended,
                "locked": lock.is_some(),
            }),
        },
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    state.login_limiter.record_failure(ip, email);
    Err(ApiError::unauthorized_code(
        "mfa_invalid_code",
        "The code is not correct.",
    ))
}

/// Turn off a user's second factor, for someone who lost their authenticator
/// and recovery codes. Signs them out everywhere; they set it up again on
/// their next sign-in if the instance requires it. Not for your own: use
/// `POST /me/mfa/totp/disable`.
#[utoipa::path(
    post,
    path = "/users/{id}/mfa/reset",
    tag = "users",
    operation_id = "resetUserMfa",
    params(("id" = Uuid, Path, description = "User id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "Off, whether or not it was on; the user is signed out"),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such user",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "It is your own account (own_account)",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn reset(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let id = UserId::from_uuid(id);
    current.authorize(Action::UserMfaReset, Resource::User(id))?;
    if id == current.user().id {
        return Err(ApiError::conflict(
            "own_account",
            "To turn off your own two-factor authentication, use your account's security settings.",
        ));
    }
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let user = db::users::get_active_for_update(&mut *tx, id).await?;
    if user.role.is_admin() {
        current.authorize(Action::AdministratorManage, Resource::Instance)?;
    }
    let removed = db::mfa::remove_all(&mut tx, id).await?;
    let sessions = db::sessions::delete_for_user(&mut *tx, id).await?;
    db::audit::record(
        &mut *tx,
        &db::audit::Entry {
            actor_id: Some(current.user().id),
            organization_id: None,
            action: "mfa.reset",
            resource_type: "user",
            resource_id: Some(id.as_uuid()),
            ip,
            detail: serde_json::json!({
                "email": user.email.as_str(),
                "had_mfa": removed.had_mfa,
                "sessions_ended": sessions,
            }),
        },
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}
