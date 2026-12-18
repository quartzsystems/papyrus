// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Roles: the built-in ones, and custom roles administrators define.

use axum::{
    extract::State,
    http::{StatusCode, header},
    response::IntoResponse,
};
use model::{BuiltInRole, CustomRole, RoleId, RoleInput};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use authz::{Action, Resource};

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::{Json, Path, Query},
    session::{ClientIp, CurrentSession},
    views::{PermissionView, RoleView, permission_views},
};

/// A built-in role. Names and descriptions belong to the client.
#[derive(Debug, Serialize, ToSchema)]
pub struct BuiltInRoleView {
    pub role: RoleView,
    pub permissions: Vec<PermissionView>,
    /// Active users with the role.
    pub user_count: i64,
}

/// A custom role.
#[derive(Debug, Serialize, ToSchema)]
pub struct CustomRoleView {
    pub id: Uuid,
    /// A random nine-digit number for short web addresses.
    pub short_id: i64,
    pub name: String,
    /// May be empty.
    pub description: String,
    pub permissions: Vec<PermissionView>,
    /// Active users with the role.
    pub user_count: i64,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

impl CustomRoleView {
    fn new(r: &CustomRole, user_count: i64) -> Self {
        Self {
            id: r.id.as_uuid(),
            short_id: r.short_id,
            name: r.name.clone(),
            description: r.description.clone(),
            permissions: permission_views(r.permissions),
            user_count,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

/// Every role.
#[derive(Debug, Serialize, ToSchema)]
pub struct RolesView {
    /// From most to least powerful.
    pub built_in: Vec<BuiltInRoleView>,
    /// By name.
    pub custom: Vec<CustomRoleView>,
}

/// A custom role's fields.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RoleBody {
    /// 1 to 100 characters, unique ignoring case.
    pub name: String,
    /// At most 500 characters.
    #[serde(default)]
    pub description: String,
    /// Administrator-only permissions are refused.
    pub permissions: Vec<PermissionView>,
}

impl RoleBody {
    fn input(&self) -> Result<RoleInput, model::ValidationError> {
        let names: Vec<&str> = self.permissions.iter().map(|p| p.name()).collect();
        RoleInput::new(&self.name, &self.description, &names)
    }
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct DeleteParams {
    /// The built-in role the role's users get instead: manager, editor,
    /// creator or read_only (default).
    pub replacement: Option<RoleView>,
}

fn audit<'a>(
    current: &CurrentSession,
    ip: Option<std::net::IpAddr>,
    action: &'a str,
    role: RoleId,
    detail: serde_json::Value,
) -> db::audit::Entry<'a> {
    db::audit::Entry {
        actor_id: Some(current.user().id),
        organization_id: None,
        action,
        resource_type: "role",
        resource_id: Some(role.as_uuid()),
        ip,
        detail,
    }
}

fn name_conflict(e: db::Error) -> ApiError {
    match e {
        db::Error::Conflict(_) => {
            ApiError::conflict("name_taken", "Another role already has this name.")
        }
        other => other.into(),
    }
}

/// The built-in roles and the custom roles, with how many users have each.
#[utoipa::path(
    get,
    path = "/roles",
    tag = "roles",
    operation_id = "listRoles",
    security(("session" = [])),
    responses(
        (status = OK, description = "The roles", body = RolesView),
        (status = FORBIDDEN, description = "Cannot manage roles or users",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    current: CurrentSession,
) -> ApiResult<axum::Json<RolesView>> {
    current.authorize(Action::RoleList, Resource::Instance)?;
    let counts = db::roles::user_counts(&state.pool).await?;
    let count = |role: &str, custom: Option<RoleId>| {
        counts
            .iter()
            .find(|(r, c, _)| r == role && *c == custom)
            .map_or(0, |(_, _, n)| *n)
    };
    let custom = db::roles::list(&state.pool).await?;
    Ok(axum::Json(RolesView {
        built_in: BuiltInRole::ALL
            .into_iter()
            .map(|r| BuiltInRoleView {
                role: r.into(),
                permissions: permission_views(r.permissions()),
                user_count: count(r.as_str(), None),
            })
            .collect(),
        custom: custom
            .iter()
            .map(|r| CustomRoleView::new(r, count("custom", Some(r.id))))
            .collect(),
    }))
}

/// Create a custom role.
#[utoipa::path(
    post,
    path = "/roles",
    tag = "roles",
    operation_id = "createRole",
    request_body = RoleBody,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = CREATED, description = "Created", body = CustomRoleView,
            headers(("location" = String, description = "URL of the new role"))),
        (status = FORBIDDEN, description = "Not an administrator",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The name is taken",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid input",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Json(body): Json<RoleBody>,
) -> ApiResult<impl IntoResponse> {
    current.authorize(Action::RoleCreate, Resource::Instance)?;
    let input = body.input()?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let role = db::roles::create(&mut *tx, &input)
        .await
        .map_err(name_conflict)?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "role.create",
            role.id,
            serde_json::json!({ "name": role.name, "permissions": role.permissions.names() }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, format!("/api/v1/roles/{}", role.id))],
        axum::Json(CustomRoleView::new(&role, 0)),
    ))
}

/// Replace a custom role's name, description and permissions. Its users have
/// the new permissions on their next request.
#[utoipa::path(
    put,
    path = "/roles/{id}",
    tag = "roles",
    operation_id = "updateRole",
    params(("id" = Uuid, Path, description = "Role id")),
    request_body = RoleBody,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Updated", body = CustomRoleView),
        (status = FORBIDDEN, description = "Not an administrator",
            body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such role",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The name is taken",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid input",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
    Json(body): Json<RoleBody>,
) -> ApiResult<axum::Json<CustomRoleView>> {
    let id = RoleId::from_uuid(id);
    current.authorize(Action::RoleUpdate, Resource::Role(id))?;
    let input = body.input()?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    db::roles::lock(&mut *tx, id).await?;
    let before = db::roles::get(&mut *tx, id).await?;
    let after = db::roles::update(&mut *tx, id, &input)
        .await
        .map_err(name_conflict)?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "role.update",
            id,
            serde_json::json!({
                "name": { "from": before.name, "to": after.name },
                "permissions": {
                    "from": before.permissions.names(),
                    "to": after.permissions.names(),
                },
            }),
        ),
    )
    .await?;
    let counts = db::roles::user_counts(&mut *tx).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    let users = counts
        .iter()
        .find(|(_, c, _)| *c == Some(id))
        .map_or(0, |(_, _, n)| *n);
    Ok(axum::Json(CustomRoleView::new(&after, users)))
}

/// Delete a custom role. Its users get the `replacement` role.
#[utoipa::path(
    delete,
    path = "/roles/{id}",
    tag = "roles",
    operation_id = "deleteRole",
    params(("id" = Uuid, Path, description = "Role id"), DeleteParams),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "Deleted"),
        (status = FORBIDDEN, description = "Not an administrator",
            body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such role",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "The replacement is not manager, editor, creator or read_only",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn delete(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
    Query(params): Query<DeleteParams>,
) -> ApiResult<StatusCode> {
    let id = RoleId::from_uuid(id);
    current.authorize(Action::RoleDelete, Resource::Role(id))?;
    let replacement = match params.replacement.unwrap_or(RoleView::ReadOnly).built_in() {
        Some(r) if r != BuiltInRole::Admin => r,
        _ => {
            return Err(ApiError::validation(
                "replacement must be manager, editor, creator or read_only",
            ));
        }
    };
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    db::roles::lock(&mut *tx, id).await?;
    let role = db::roles::get(&mut *tx, id).await?;
    let moved = db::roles::delete(&mut tx, id, replacement).await?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "role.delete",
            id,
            serde_json::json!({
                "name": role.name,
                "replacement": replacement.as_str(),
                "users_moved": moved,
            }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}
