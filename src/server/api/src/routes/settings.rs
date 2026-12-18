// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Instance settings.

use axum::extract::State;

use authz::{Action, Resource};

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::Json,
    session::{ClientIp, CurrentSession},
    views::{PasswordPolicyView, SecuritySettings},
};

/// Sign-in and password rules.
#[utoipa::path(
    get,
    path = "/settings/security",
    tag = "settings",
    operation_id = "getSecuritySettings",
    security(("session" = [])),
    responses(
        (status = OK, description = "The security settings", body = SecuritySettings),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Cannot manage settings",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn security(
    State(state): State<AppState>,
    current: CurrentSession,
) -> ApiResult<axum::Json<SecuritySettings>> {
    current.authorize(Action::SettingsRead, Resource::Instance)?;
    Ok(axum::Json(
        db::settings::security(&state.pool).await?.into(),
    ))
}

/// Change the sign-in and password rules. Requiring MFA takes effect on every
/// user's next request; a new password policy applies to passwords set from
/// now on.
#[utoipa::path(
    put,
    path = "/settings/security",
    tag = "settings",
    operation_id = "updateSecuritySettings",
    request_body = SecuritySettings,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "The settings as saved", body = SecuritySettings),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Cannot manage settings",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid input",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn update_security(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Json(body): Json<SecuritySettings>,
) -> ApiResult<axum::Json<SecuritySettings>> {
    current.authorize(Action::SettingsUpdate, Resource::Instance)?;
    let after = model::SecuritySettings::from(body);
    after.validate()?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let before = db::settings::security_for_update(&mut *tx).await?;
    if before == after {
        return Ok(axum::Json(after.into()));
    }
    db::settings::set_security(&mut *tx, &after).await?;
    db::audit::record(
        &mut *tx,
        &db::audit::Entry {
            actor_id: Some(current.user().id),
            organization_id: None,
            action: "settings.update",
            resource_type: "settings",
            resource_id: None,
            ip,
            detail: serde_json::json!({ "key": "security", "from": before, "to": after }),
        },
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(after.into()))
}

/// What a new password must contain, for anyone signed in: forms check it
/// before sending a password.
#[utoipa::path(
    get,
    path = "/password-policy",
    tag = "settings",
    operation_id = "getPasswordPolicy",
    security(("session" = [])),
    responses(
        (status = OK, description = "The password policy", body = PasswordPolicyView),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn password_policy(
    State(state): State<AppState>,
    current: CurrentSession,
) -> ApiResult<axum::Json<PasswordPolicyView>> {
    current.authorize(Action::PasswordPolicyRead, Resource::Instance)?;
    Ok(axum::Json(
        db::settings::security(&state.pool)
            .await?
            .password_policy
            .into(),
    ))
}
