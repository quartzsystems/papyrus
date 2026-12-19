// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The sidebar inside an organization: the instance's default layout, and an
//! organization's own in its place.

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use authz::{Action, Resource};
use model::{OrganizationId, SidebarGroup, SidebarItem, SidebarLayout};

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::{Json, Path},
    routes::organizations::{authorize_in, resolve as resolve_organization},
    session::{ClientIp, CurrentSession},
};

/// A page of an organization the sidebar can list. Home is always first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SidebarPage {
    Contacts,
    Locations,
    Passwords,
    Documents,
    /// Vendors / Support.
    Vendors,
    Configurations,
}

impl From<SidebarItem> for SidebarPage {
    fn from(i: SidebarItem) -> Self {
        match i {
            SidebarItem::Contacts => Self::Contacts,
            SidebarItem::Locations => Self::Locations,
            SidebarItem::Passwords => Self::Passwords,
            SidebarItem::Documents => Self::Documents,
            SidebarItem::Vendors => Self::Vendors,
            SidebarItem::Configurations => Self::Configurations,
        }
    }
}

impl From<SidebarPage> for SidebarItem {
    fn from(p: SidebarPage) -> Self {
        match p {
            SidebarPage::Contacts => Self::Contacts,
            SidebarPage::Locations => Self::Locations,
            SidebarPage::Passwords => Self::Passwords,
            SidebarPage::Documents => Self::Documents,
            SidebarPage::Vendors => Self::Vendors,
            SidebarPage::Configurations => Self::Configurations,
        }
    }
}

/// A header and the pages under it, in order.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SidebarHeader {
    pub title: String,
    pub items: Vec<SidebarPage>,
}

/// The headers, in order. A page under no header is not listed.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SidebarLayoutView {
    pub groups: Vec<SidebarHeader>,
}

impl From<SidebarLayout> for SidebarLayoutView {
    fn from(l: SidebarLayout) -> Self {
        Self {
            groups: l
                .groups
                .into_iter()
                .map(|g| SidebarHeader {
                    title: g.title,
                    items: g.items.into_iter().map(SidebarPage::from).collect(),
                })
                .collect(),
        }
    }
}

impl TryFrom<SidebarLayoutView> for SidebarLayout {
    type Error = model::ValidationError;

    fn try_from(v: SidebarLayoutView) -> Result<Self, Self::Error> {
        Self::new(
            v.groups
                .into_iter()
                .map(|g| SidebarGroup {
                    title: g.title,
                    items: g.items.into_iter().map(SidebarItem::from).collect(),
                })
                .collect(),
        )
    }
}

/// The sidebar an organization shows.
#[derive(Debug, Serialize, ToSchema)]
pub struct OrganizationSidebar {
    pub groups: Vec<SidebarHeader>,
    /// It has a layout of its own; otherwise it shows the default.
    pub customized: bool,
}

/// The layout every organization without one of its own shows.
#[utoipa::path(
    get,
    path = "/settings/organization-sidebar",
    tag = "settings",
    operation_id = "getDefaultOrganizationSidebar",
    security(("session" = [])),
    responses(
        (status = OK, description = "The default layout", body = SidebarLayoutView),
        (status = FORBIDDEN, description = "Cannot manage settings",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn default_layout(
    State(state): State<AppState>,
    current: CurrentSession,
) -> ApiResult<axum::Json<SidebarLayoutView>> {
    current.authorize(Action::SettingsRead, Resource::Instance)?;
    Ok(axum::Json(
        db::settings::organization_sidebar(&state.pool)
            .await?
            .into(),
    ))
}

/// Change the layout every organization without one of its own shows.
#[utoipa::path(
    put,
    path = "/settings/organization-sidebar",
    tag = "settings",
    operation_id = "updateDefaultOrganizationSidebar",
    request_body = SidebarLayoutView,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "The layout as saved", body = SidebarLayoutView),
        (status = FORBIDDEN, description = "Cannot manage settings",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid input",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn update_default_layout(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Json(body): Json<SidebarLayoutView>,
) -> ApiResult<axum::Json<SidebarLayoutView>> {
    current.authorize(Action::SettingsUpdate, Resource::Instance)?;
    let after = SidebarLayout::try_from(body)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let before = db::settings::organization_sidebar_for_update(&mut *tx).await?;
    if before != after {
        db::settings::set_organization_sidebar(&mut *tx, &after).await?;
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
                    "key": "organization_sidebar", "from": before, "to": after,
                }),
            },
        )
        .await?;
    }
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(after.into()))
}

async fn shown(conn: &mut db::PgConnection, org: OrganizationId) -> ApiResult<OrganizationSidebar> {
    let own = db::organizations::sidebar(&mut *conn, org).await?;
    let customized = own.is_some();
    let layout = match own {
        Some(l) => l,
        None => db::settings::organization_sidebar(&mut *conn).await?,
    };
    Ok(OrganizationSidebar {
        groups: SidebarLayoutView::from(layout).groups,
        customized,
    })
}

/// The sidebar an organization shows: its own layout, or the default.
#[utoipa::path(
    get,
    path = "/organizations/{id}/sidebar",
    tag = "organizations",
    operation_id = "getOrganizationSidebar",
    params(("id" = String, Path, description = "Organization id or short id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The sidebar", body = OrganizationSidebar),
        (status = NOT_FOUND, description = "No such organization",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn organization_layout(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<String>,
) -> ApiResult<axum::Json<OrganizationSidebar>> {
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let org = resolve_organization(&mut conn, &id).await?;
    authorize_in(&current, Action::OrganizationRead, org)?;
    Ok(axum::Json(shown(&mut conn, org).await?))
}

/// Who manages an organization's sidebar: those who manage settings, among
/// the organizations they may access.
async fn manageable(
    conn: &mut db::PgConnection,
    current: &CurrentSession,
    id: &str,
) -> ApiResult<OrganizationId> {
    let org = resolve_organization(&mut *conn, id).await?;
    authorize_in(current, Action::OrganizationRead, org)?;
    current.authorize(Action::SettingsUpdate, Resource::Instance)?;
    Ok(org)
}

fn audit<'a>(
    current: &CurrentSession,
    ip: Option<std::net::IpAddr>,
    action: &'a str,
    org: OrganizationId,
    detail: serde_json::Value,
) -> db::audit::Entry<'a> {
    db::audit::Entry {
        actor_id: Some(current.user().id),
        organization_id: Some(org),
        action,
        resource_type: "organization",
        resource_id: Some(org.as_uuid()),
        ip,
        detail,
    }
}

/// Give an organization a sidebar layout of its own, in place of the default.
#[utoipa::path(
    put,
    path = "/organizations/{id}/sidebar",
    tag = "organizations",
    operation_id = "updateOrganizationSidebar",
    params(("id" = String, Path, description = "Organization id or short id")),
    request_body = SidebarLayoutView,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "The sidebar as saved", body = OrganizationSidebar),
        (status = NOT_FOUND, description = "No such organization",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Cannot manage settings",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid input",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn update_organization_layout(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<String>,
    Json(body): Json<SidebarLayoutView>,
) -> ApiResult<axum::Json<OrganizationSidebar>> {
    let after = SidebarLayout::try_from(body)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let org = manageable(&mut tx, &current, &id).await?;
    let before = db::organizations::sidebar_for_update(&mut *tx, org).await?;
    if before.as_ref() != Some(&after) {
        db::organizations::set_sidebar(&mut *tx, org, Some(&after)).await?;
        db::audit::record(
            &mut *tx,
            &audit(
                &current,
                ip,
                "organization.sidebar_update",
                org,
                serde_json::json!({ "from": before, "to": after }),
            ),
        )
        .await?;
    }
    let view = shown(&mut tx, org).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(view))
}

/// Put an organization back on the default sidebar.
#[utoipa::path(
    delete,
    path = "/organizations/{id}/sidebar",
    tag = "organizations",
    operation_id = "resetOrganizationSidebar",
    params(("id" = String, Path, description = "Organization id or short id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "It shows the default"),
        (status = NOT_FOUND, description = "No such organization",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Cannot manage settings",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn reset_organization_layout(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let org = manageable(&mut tx, &current, &id).await?;
    if let Some(before) = db::organizations::sidebar_for_update(&mut *tx, org).await? {
        db::organizations::set_sidebar(&mut *tx, org, None).await?;
        db::audit::record(
            &mut *tx,
            &audit(
                &current,
                ip,
                "organization.sidebar_reset",
                org,
                serde_json::json!({ "from": before }),
            ),
        )
        .await?;
    }
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}
