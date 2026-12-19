// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The instance's look: its logo, accent colour and corners, shown to
//! everyone, signed in or not; and the address it is reached at.

use axum::{
    body::Body,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use model::{Avatar, OffsetDateTime};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use authz::{Action, Resource};

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::Json,
    session::{ClientIp, CurrentSession},
};

/// How round corners are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CornerRadius {
    None,
    Xs,
    Sm,
    Md,
    Lg,
}

impl From<model::CornerRadius> for CornerRadius {
    fn from(r: model::CornerRadius) -> Self {
        match r {
            model::CornerRadius::None => Self::None,
            model::CornerRadius::Xs => Self::Xs,
            model::CornerRadius::Sm => Self::Sm,
            model::CornerRadius::Md => Self::Md,
            model::CornerRadius::Lg => Self::Lg,
        }
    }
}

impl From<CornerRadius> for model::CornerRadius {
    fn from(r: CornerRadius) -> Self {
        match r {
            CornerRadius::None => Self::None,
            CornerRadius::Xs => Self::Xs,
            CornerRadius::Sm => Self::Sm,
            CornerRadius::Md => Self::Md,
            CornerRadius::Lg => Self::Lg,
        }
    }
}

/// How the instance looks: for every page, the sign-in page too.
#[derive(Debug, Serialize, ToSchema)]
pub struct BrandingView {
    /// The accent colour, `#rrggbb`; null for the Papyrus green.
    #[schema(required = true)]
    pub accent: Option<String>,
    pub radius: CornerRadius,
    /// The instance's own logo; null for the Papyrus one.
    #[schema(required = true)]
    pub logo_url: Option<String>,
    /// Users can reset a forgotten password by e-mail: e-mail is on and the
    /// site URL is set. The sign-in page offers it.
    pub password_reset: bool,
}

/// The branding settings, as an administrator edits them.
#[derive(Debug, Serialize, ToSchema)]
pub struct BrandingSettingsView {
    #[schema(required = true)]
    pub accent: Option<String>,
    pub radius: CornerRadius,
    /// Where users reach this instance, such as `https://papyrus.example.com`.
    /// Links in e-mail, such as password resets, lead there.
    #[schema(required = true)]
    pub site_url: Option<String>,
    #[schema(required = true)]
    pub logo_url: Option<String>,
}

/// New branding settings. The logo is set apart.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateBranding {
    /// `#rrggbb`, or null for the Papyrus green.
    #[serde(default)]
    pub accent: Option<String>,
    pub radius: CornerRadius,
    /// An `https://` or `http://` address, or null for none.
    #[serde(default)]
    pub site_url: Option<String>,
}

/// The URL of the instance's logo as of `updated_at`.
fn logo_url(updated_at: OffsetDateTime) -> String {
    format!(
        "/api/v1/branding/logo?v={}",
        updated_at.unix_timestamp_nanos() / 1_000_000
    )
}

async fn settings_view(
    ex: &mut db::PgConnection,
    s: model::BrandingSettings,
) -> ApiResult<BrandingSettingsView> {
    let logo = db::settings::logo_updated_at(&mut *ex).await?;
    Ok(BrandingSettingsView {
        accent: s.accent,
        radius: s.radius.into(),
        site_url: s.site_url,
        logo_url: logo.map(logo_url),
    })
}

/// How the instance looks. Anyone may ask, signed in or not: the sign-in page
/// is drawn with it.
#[utoipa::path(
    get,
    path = "/branding",
    tag = "settings",
    operation_id = "getBranding",
    responses((status = OK, description = "The instance's look", body = BrandingView))
)]
pub async fn branding(State(state): State<AppState>) -> ApiResult<axum::Json<BrandingView>> {
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let s = db::settings::branding(&mut *conn).await?;
    let logo = db::settings::logo_updated_at(&mut *conn).await?;
    drop(conn);
    Ok(axum::Json(BrandingView {
        accent: s.accent,
        radius: s.radius.into(),
        logo_url: logo.map(logo_url),
        password_reset: crate::routes::password_reset::available(&state.pool).await?,
    }))
}

/// The instance's own logo. Anyone may ask; the URL from `logo_url` changes
/// with the logo, so the response may be cached for good.
#[utoipa::path(
    get,
    path = "/branding/logo",
    tag = "settings",
    operation_id = "getBrandingLogo",
    responses(
        (status = OK, description = "The logo",
            content(
                (Vec<u8> = "image/png"),
                (Vec<u8> = "image/jpeg"),
                (Vec<u8> = "image/webp"),
            )),
        (status = NOT_FOUND, description = "The instance shows the Papyrus logo",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn logo(State(state): State<AppState>) -> ApiResult<Response> {
    let stored = db::settings::logo(&state.pool)
        .await?
        .ok_or_else(|| ApiError::not_found("The instance has no logo of its own."))?;
    Ok((
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static(stored.format.content_type()),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            ),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
            (
                header::CONTENT_SECURITY_POLICY,
                HeaderValue::from_static("default-src 'none'; sandbox"),
            ),
        ],
        stored.data,
    )
        .into_response())
}

/// The branding settings, with the site URL.
#[utoipa::path(
    get,
    path = "/settings/branding",
    tag = "settings",
    operation_id = "getBrandingSettings",
    security(("session" = [])),
    responses(
        (status = OK, description = "The branding settings", body = BrandingSettingsView),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Cannot manage settings",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn settings(
    State(state): State<AppState>,
    current: CurrentSession,
) -> ApiResult<axum::Json<BrandingSettingsView>> {
    current.authorize(Action::SettingsRead, Resource::Instance)?;
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let s = db::settings::branding(&mut *conn).await?;
    Ok(axum::Json(settings_view(&mut conn, s).await?))
}

/// Change the accent colour, corners and site URL.
#[utoipa::path(
    put,
    path = "/settings/branding",
    tag = "settings",
    operation_id = "updateBrandingSettings",
    request_body = UpdateBranding,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "The settings as saved", body = BrandingSettingsView),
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
    Json(body): Json<UpdateBranding>,
) -> ApiResult<axum::Json<BrandingSettingsView>> {
    current.authorize(Action::SettingsUpdate, Resource::Instance)?;
    let after = model::BrandingSettings {
        accent: body.accent,
        radius: body.radius.into(),
        site_url: body.site_url,
    }
    .normalize()?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let before = db::settings::branding_for_update(&mut *tx).await?;
    if before != after {
        db::settings::set_branding(&mut *tx, &after).await?;
        db::audit::record(
            &mut *tx,
            &db::audit::Entry {
                actor_id: Some(current.user().id),
                organization_id: None,
                action: "settings.update",
                resource_type: "settings",
                resource_id: None,
                ip,
                detail: serde_json::json!({ "key": "branding", "from": before, "to": after }),
            },
        )
        .await?;
    }
    let view = settings_view(&mut tx, after).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(view))
}

/// Show this logo in place of Papyrus's. The body is the image itself: PNG,
/// JPEG or WebP, at most 512 KiB. The format is read from the file.
#[utoipa::path(
    put,
    path = "/settings/branding/logo",
    tag = "settings",
    operation_id = "setBrandingLogo",
    request_body(
        description = "The image file",
        content(
            (Vec<u8> = "image/png"),
            (Vec<u8> = "image/jpeg"),
            (Vec<u8> = "image/webp"),
        )
    ),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "The settings, with the new logo_url", body = BrandingSettingsView),
        (status = FORBIDDEN, description = "Cannot manage settings",
            body = Problem, content_type = "application/problem+json"),
        (status = PAYLOAD_TOO_LARGE, description = "The image is larger than 512 KiB",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "The file is not a PNG, JPEG or WebP image",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn set_logo(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    body: Body,
) -> ApiResult<axum::Json<BrandingSettingsView>> {
    current.authorize(Action::SettingsUpdate, Resource::Instance)?;
    let data = axum::body::to_bytes(body, model::MAX_AVATAR_BYTES)
        .await
        .map_err(|_| {
            ApiError::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "too_large",
                format!(
                    "The image is larger than {} KiB.",
                    model::MAX_AVATAR_BYTES / 1024
                ),
            )
        })?;
    let image = Avatar::new(data.to_vec())?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    db::settings::set_logo(&mut *tx, &image).await?;
    db::audit::record(
        &mut *tx,
        &db::audit::Entry {
            actor_id: Some(current.user().id),
            organization_id: None,
            action: "settings.logo_set",
            resource_type: "settings",
            resource_id: None,
            ip,
            detail: serde_json::json!({
                "content_type": image.format().content_type(),
                "bytes": image.data().len(),
            }),
        },
    )
    .await?;
    let s = db::settings::branding(&mut *tx).await?;
    let view = settings_view(&mut tx, s).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(view))
}

/// Go back to the Papyrus logo.
#[utoipa::path(
    delete,
    path = "/settings/branding/logo",
    tag = "settings",
    operation_id = "removeBrandingLogo",
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "The settings, without a logo", body = BrandingSettingsView),
        (status = FORBIDDEN, description = "Cannot manage settings",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn remove_logo(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
) -> ApiResult<axum::Json<BrandingSettingsView>> {
    current.authorize(Action::SettingsUpdate, Resource::Instance)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    if db::settings::remove_logo(&mut *tx).await? {
        db::audit::record(
            &mut *tx,
            &db::audit::Entry {
                actor_id: Some(current.user().id),
                organization_id: None,
                action: "settings.logo_remove",
                resource_type: "settings",
                resource_id: None,
                ip,
                detail: serde_json::json!({}),
            },
        )
        .await?;
    }
    let s = db::settings::branding(&mut *tx).await?;
    let view = settings_view(&mut tx, s).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(view))
}
