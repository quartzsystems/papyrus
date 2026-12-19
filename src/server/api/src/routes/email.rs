// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The SMTP server Papyrus sends e-mail through, such as password resets.

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use authz::{Action, Resource};

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::Json,
    mailer::{self, Mail, PASSWORD_ROW},
    session::{ClientIp, CurrentSession},
};

/// How the connection to the mail server is protected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SmtpSecurity {
    /// Upgraded with STARTTLS, which must succeed (usually port 587).
    Starttls,
    /// TLS from the start (usually port 465).
    Tls,
    /// Never encrypted.
    None,
}

/// How Papyrus signs in to the mail server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SmtpAuth {
    /// A user name and password.
    Password,
    /// No sign-in.
    None,
}

/// The e-mail settings. The password is never sent back: `password_set` says
/// whether there is one.
#[derive(Debug, Serialize, ToSchema)]
pub struct EmailSettingsView {
    pub enabled: bool,
    pub host: String,
    pub port: u16,
    pub security: SmtpSecurity,
    pub auth: SmtpAuth,
    pub username: String,
    pub password_set: bool,
    pub from_address: String,
    pub from_name: String,
}

impl From<&model::EmailSettings> for EmailSettingsView {
    fn from(s: &model::EmailSettings) -> Self {
        Self {
            enabled: s.enabled,
            host: s.host.clone(),
            port: s.port,
            security: match s.security {
                model::SmtpSecurity::Starttls => SmtpSecurity::Starttls,
                model::SmtpSecurity::Tls => SmtpSecurity::Tls,
                model::SmtpSecurity::None => SmtpSecurity::None,
            },
            auth: match s.auth {
                model::SmtpAuth::Password => SmtpAuth::Password,
                model::SmtpAuth::None => SmtpAuth::None,
            },
            username: s.username.clone(),
            password_set: s.password_sealed.is_some(),
            from_address: s.from_address.clone(),
            from_name: s.from_name.clone(),
        }
    }
}

/// New e-mail settings.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateEmailSettings {
    pub enabled: bool,
    pub host: String,
    pub port: u16,
    pub security: SmtpSecurity,
    pub auth: SmtpAuth,
    #[serde(default)]
    pub username: String,
    /// A new password; left out or null keeps the one saved.
    #[serde(default)]
    pub password: Option<String>,
    pub from_address: String,
    #[serde(default)]
    pub from_name: String,
}

/// Who a test message goes to.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EmailTest {
    pub to: String,
}

/// The longest SMTP password accepted.
const MAX_PASSWORD_BYTES: usize = 1024;

/// The e-mail settings.
#[utoipa::path(
    get,
    path = "/settings/email",
    tag = "settings",
    operation_id = "getEmailSettings",
    security(("session" = [])),
    responses(
        (status = OK, description = "The e-mail settings", body = EmailSettingsView),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Cannot manage settings",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn settings(
    State(state): State<AppState>,
    current: CurrentSession,
) -> ApiResult<axum::Json<EmailSettingsView>> {
    current.authorize(Action::SettingsRead, Resource::Instance)?;
    let s = db::settings::email(&state.pool).await?;
    Ok(axum::Json((&s).into()))
}

/// Change how e-mail is sent. The password is sealed before it is stored.
#[utoipa::path(
    put,
    path = "/settings/email",
    tag = "settings",
    operation_id = "updateEmailSettings",
    request_body = UpdateEmailSettings,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "The settings as saved", body = EmailSettingsView),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Cannot manage settings",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid input",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn update_settings(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Json(body): Json<UpdateEmailSettings>,
) -> ApiResult<axum::Json<EmailSettingsView>> {
    current.authorize(Action::SettingsUpdate, Resource::Instance)?;
    let new_password = match body.password {
        Some(p) if p.is_empty() => None,
        Some(p) if p.len() > MAX_PASSWORD_BYTES => {
            return Err(model::ValidationError::new("password", "is too long").into());
        }
        Some(p) => Some(
            state
                .auth_key
                .seal(p.as_bytes(), PASSWORD_ROW)
                .map_err(ApiError::internal)?,
        ),
        None => None,
    };
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let before = db::settings::email_for_update(&mut *tx).await?;
    let password_changed = new_password.is_some();
    let after = model::EmailSettings {
        enabled: body.enabled,
        host: body.host,
        port: body.port,
        security: match body.security {
            SmtpSecurity::Starttls => model::SmtpSecurity::Starttls,
            SmtpSecurity::Tls => model::SmtpSecurity::Tls,
            SmtpSecurity::None => model::SmtpSecurity::None,
        },
        auth: match body.auth {
            SmtpAuth::Password => model::SmtpAuth::Password,
            SmtpAuth::None => model::SmtpAuth::None,
        },
        username: body.username,
        password_sealed: new_password.or_else(|| before.password_sealed.clone()),
        from_address: body.from_address,
        from_name: body.from_name,
    }
    .normalize()?;
    if before != after {
        db::settings::set_email(&mut *tx, &after).await?;
        // The views, never the sealed password.
        db::audit::record(
            &mut *tx,
            &db::audit::Entry {
                actor_id: Some(current.user().id),
                organization_id: None,
                action: "settings.update",
                resource_type: "settings",
                resource_id: None,
                ip,
                detail: serde_json::json!({
                    "key": "email",
                    "from": EmailSettingsView::from(&before),
                    "to": EmailSettingsView::from(&after),
                    "password_changed": password_changed,
                }),
            },
        )
        .await?;
    }
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json((&after).into()))
}

/// Send a test message with the saved settings, to check them.
#[utoipa::path(
    post,
    path = "/settings/email/test",
    tag = "settings",
    operation_id = "sendTestEmail",
    request_body = EmailTest,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "The mail server took the message"),
        (status = FORBIDDEN, description = "Cannot manage settings",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Sending e-mail is turned off",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Not an e-mail address",
            body = Problem, content_type = "application/problem+json"),
        (status = BAD_GATEWAY, description = "The mail server refused it or could not be reached",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn send_test(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Json(body): Json<EmailTest>,
) -> ApiResult<StatusCode> {
    current.authorize(Action::SettingsUpdate, Resource::Instance)?;
    let to = model::Email::parse(&body.to)
        .map_err(|_| model::ValidationError::new("to", "is not an e-mail address"))?;
    let settings = db::settings::email(&state.pool).await?;
    let site = db::settings::branding(&state.pool).await?.site_url;
    let body_text = format!(
        "This is a test message from Papyrus, sent by {}.\n\n\
         E-mail is set up: password resets and notifications can be sent.\n{}",
        current.user().email,
        site.map(|s| format!("\n{s}\n")).unwrap_or_default(),
    );
    let sent = mailer::send(
        &settings,
        &state.auth_key,
        Mail {
            to: to.as_str(),
            subject: "Papyrus test message",
            body: body_text,
        },
    )
    .await;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    db::audit::record(
        &mut *tx,
        &db::audit::Entry {
            actor_id: Some(current.user().id),
            organization_id: None,
            action: "settings.email_test",
            resource_type: "settings",
            resource_id: None,
            ip,
            detail: serde_json::json!({
                "to": to.as_str(),
                "sent": sent.is_ok(),
            }),
        },
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    match sent {
        Ok(()) => Ok(StatusCode::NO_CONTENT),
        Err(mailer::SendError::Off) => Err(ApiError::conflict(
            "email_off",
            "Sending e-mail is turned off. Turn it on and save first.",
        )),
        Err(e @ mailer::SendError::Address(_)) => Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid",
            e.to_string(),
        )),
        Err(e) => Err(ApiError::new(
            StatusCode::BAD_GATEWAY,
            "smtp",
            e.to_string(),
        )),
    }
}
