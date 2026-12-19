// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Resetting a forgotten password by e-mail: a link to the site URL, with a
//! token only the e-mail holds, that works once and expires.

use axum::{extract::State, http::StatusCode};
use model::{Email, User, UserId};
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

use authz::{Action, Resource};

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::{Json, Path},
    hashing,
    mailer::{self, Mail},
    routes::users::{authorize_role, check_new_password},
    session::{ClientIp, CurrentSession},
};

/// How long a link asked for on the sign-in page works.
pub const REQUESTED_MINUTES: i32 = 60;
/// How long a link an administrator sends works.
pub const SENT_MINUTES: i32 = 24 * 60;

/// The address to send a link to.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RequestPasswordReset {
    pub email: String,
}

/// A link's token.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PasswordResetToken {
    pub token: String,
}

/// A link's token and the new password.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CompletePasswordReset {
    pub token: String,
    pub password: String,
}

/// Where links lead, and the settings to send them with; or why there are none.
async fn ready(state: &AppState) -> ApiResult<(model::EmailSettings, String)> {
    let email = db::settings::email(&state.pool).await?;
    let site = db::settings::branding(&state.pool).await?.site_url;
    match site {
        Some(site) if email.enabled => Ok((email, site)),
        _ => Err(ApiError::conflict(
            "unavailable",
            "Password reset by email is not set up. Ask an administrator to reset your password.",
        )),
    }
}

/// Whether the sign-in page offers reset by e-mail: e-mail is on and the
/// site URL is set.
pub async fn available(pool: &db::PgPool) -> ApiResult<bool> {
    let email = db::settings::email(pool).await?;
    let site = db::settings::branding(pool).await?.site_url;
    Ok(email.enabled && site.is_some())
}

fn expired() -> ApiError {
    ApiError::new(
        StatusCode::GONE,
        "invalid_token",
        "This link has expired or has already been used. Ask for a new one.",
    )
}

/// Records a new link for `user` and sends it in the background, so how long
/// this takes does not tell whether the address has an account.
async fn issue(
    state: &AppState,
    ip: Option<std::net::IpAddr>,
    user: &User,
    sent_by: Option<&User>,
    minutes: i32,
) -> ApiResult<()> {
    let (settings, site) = ready(state).await?;
    let token = authn::SessionToken::generate().map_err(ApiError::internal)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    db::password_resets::create(
        &mut tx,
        user.id,
        &token.hash,
        sent_by.map(|u| u.id),
        minutes,
    )
    .await?;
    db::audit::record(
        &mut *tx,
        &db::audit::Entry {
            actor_id: Some(sent_by.map_or(user.id, |u| u.id)),
            organization_id: None,
            action: if sent_by.is_some() {
                "user.password_reset_sent"
            } else {
                "user.password_reset_requested"
            },
            resource_type: "user",
            resource_id: Some(user.id.as_uuid()),
            ip,
            detail: serde_json::json!({
                "email": user.email.as_str(),
                "valid_minutes": minutes,
            }),
        },
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;

    let link = format!("{site}/reset-password#{}", token.secret);
    let greeting = if user.first_name.is_empty() {
        "Hello,".to_owned()
    } else {
        format!("Hello {},", user.first_name)
    };
    let why = match sent_by {
        None => format!(
            "Someone asked to reset the password of your Papyrus account, {}.",
            user.email
        ),
        Some(admin) => format!(
            "{} {} sent you a link to set a new password for your Papyrus account, {}.",
            admin.first_name, admin.last_name, user.email
        ),
    };
    let lasts = if minutes % 60 == 0 && minutes >= 120 {
        format!("{} hours", minutes / 60)
    } else {
        format!("{minutes} minutes")
    };
    let body = format!(
        "{greeting}\n\n{why}\nTo choose a new password, open this link within {lasts}:\n\n\
         {link}\n\n\
         The link works once. If you did not ask for this, ignore this email: your \
         password stays as it is.\n"
    );
    let to = user.email.as_str().to_owned();
    let key = state.auth_key.clone();
    tokio::spawn(async move {
        let sent = mailer::send(
            &settings,
            &key,
            Mail {
                to: &to,
                subject: "Reset your Papyrus password",
                body,
            },
        )
        .await;
        if let Err(e) = sent {
            tracing::warn!(error = %e, "a password reset email was not sent");
        }
    });
    Ok(())
}

/// Ask for a link to reset a forgotten password. The answer is the same
/// whether or not the address has an account.
#[utoipa::path(
    post,
    path = "/auth/password-reset",
    tag = "auth",
    operation_id = "requestPasswordReset",
    request_body = RequestPasswordReset,
    responses(
        (status = ACCEPTED, description = "If an active account has this address, a link is on its way"),
        (status = CONFLICT, description = "Reset by email is not set up (unavailable)",
            body = Problem, content_type = "application/problem+json"),
        (status = TOO_MANY_REQUESTS, description = "Too many requests",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn request(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(body): Json<RequestPasswordReset>,
) -> ApiResult<StatusCode> {
    ready(&state).await?;
    // Every request counts: a link sent is not a reason to allow more.
    let _attempt = state
        .reset_limiter
        .attempt(ip, &body.email)
        .map_err(ApiError::rate_limited)?;
    let Ok(email) = Email::parse(&body.email) else {
        return Ok(StatusCode::ACCEPTED);
    };
    if let Some(found) = db::users::find_credentials(&state.pool, &email).await? {
        issue(&state, ip, &found.user, None, REQUESTED_MINUTES).await?;
    }
    Ok(StatusCode::ACCEPTED)
}

/// Whether a link still works, before a new password is typed.
#[utoipa::path(
    post,
    path = "/auth/password-reset/check",
    tag = "auth",
    operation_id = "checkPasswordReset",
    request_body = PasswordResetToken,
    responses(
        (status = NO_CONTENT, description = "The link works"),
        (status = GONE, description = "The link has expired or was used (invalid_token)",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn check(
    State(state): State<AppState>,
    Json(body): Json<PasswordResetToken>,
) -> ApiResult<StatusCode> {
    let hash = authn::hash_session_token(&body.token);
    if db::password_resets::is_valid(&state.pool, &hash).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(expired())
    }
}

/// Set a new password with a link's token. The link stops working, and the
/// account is signed out everywhere. Signing in still asks for the second
/// factor, if the account has one.
#[utoipa::path(
    post,
    path = "/auth/password-reset/complete",
    tag = "auth",
    operation_id = "completePasswordReset",
    request_body = CompletePasswordReset,
    responses(
        (status = NO_CONTENT, description = "The password is set; sign in with it"),
        (status = GONE, description = "The link has expired or was used (invalid_token)",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "The password breaks the policy",
            body = Problem, content_type = "application/problem+json"),
        (status = SERVICE_UNAVAILABLE, description = "Too many password checks at once (busy)",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn complete(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(body): Json<CompletePasswordReset>,
) -> ApiResult<StatusCode> {
    let token = authn::hash_session_token(&body.token);
    // A dead link is said so before the password is even looked at.
    if !db::password_resets::is_valid(&state.pool, &token).await? {
        return Err(expired());
    }
    check_new_password(&state, "password", &body.password).await?;
    let hash = hashing::hash(&state, body.password).await?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let Some(user) = db::password_resets::take(&mut tx, &token).await? else {
        return Err(expired());
    };
    db::users::set_password(&mut *tx, user, &hash, db::users::PasswordOrigin::Own).await?;
    let sessions = db::sessions::delete_for_user(&mut *tx, user).await?;
    let challenges = db::mfa::delete_challenges_for_user(&mut *tx, user).await?;
    db::audit::record(
        &mut *tx,
        &db::audit::Entry {
            actor_id: Some(user),
            organization_id: None,
            action: "user.password_reset_completed",
            resource_type: "user",
            resource_id: Some(user.as_uuid()),
            ip,
            detail: serde_json::json!({
                "sessions_ended": sessions,
                "challenges_ended": challenges,
            }),
        },
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Email a user a link to set a new password, working for 24 hours. Their
/// password works until they use it. Not for your own account.
#[utoipa::path(
    post,
    path = "/users/{id}/password-reset-email",
    tag = "users",
    operation_id = "sendPasswordResetEmail",
    params(("id" = Uuid, Path, description = "User id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = ACCEPTED, description = "The link is on its way"),
        (status = FORBIDDEN, description = "Cannot reset this user's password",
            body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such active user",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Your own account (own_account), or reset by email is not set up (unavailable)",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn send(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let id = UserId::from_uuid(id);
    current.authorize(Action::UserPasswordReset, Resource::User(id))?;
    if id == current.user().id {
        return Err(ApiError::conflict(
            "own_account",
            "To change your own password, use your account menu.",
        ));
    }
    let user = db::users::get(&state.pool, id).await?;
    if !user.is_active() {
        return Err(ApiError::not_found("The resource does not exist."));
    }
    if user.role.is_admin() {
        current.authorize(Action::AdministratorManage, Resource::Instance)?;
    }
    authorize_role(&current, &state.pool, user.role).await?;
    issue(&state, ip, &user, Some(current.user()), SENT_MINUTES).await?;
    Ok(StatusCode::ACCEPTED)
}
