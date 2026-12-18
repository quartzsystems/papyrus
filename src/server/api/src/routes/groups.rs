// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Groups of users and the organizations their members can access.

use axum::{
    extract::State,
    http::{StatusCode, header},
    response::IntoResponse,
};
use model::{Group, GroupId, GroupInput, OrganizationId, UserId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use authz::{Action, Resource};

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::{Json, Path},
    routes::users::{authorize_grants, hidden_organizations, id_set, visible_organization_ids},
    session::{ClientIp, CurrentSession},
};

/// A group of users.
#[derive(Debug, Serialize, ToSchema)]
pub struct GroupView {
    pub id: Uuid,
    /// A random nine-digit number for short web addresses.
    pub short_id: i64,
    pub name: String,
    /// May be empty.
    pub description: String,
    /// New organizations are added to the group as they are created.
    pub auto_add_organizations: bool,
    /// Active members.
    pub member_ids: Vec<Uuid>,
    /// Organizations the members can access through the group.
    pub organization_ids: Vec<Uuid>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

impl From<&Group> for GroupView {
    fn from(g: &Group) -> Self {
        Self {
            id: g.id.as_uuid(),
            short_id: g.short_id,
            name: g.name.clone(),
            description: g.description.clone(),
            auto_add_organizations: g.auto_add_organizations,
            member_ids: g.member_ids.iter().map(|u| u.as_uuid()).collect(),
            organization_ids: g.organization_ids.iter().map(|o| o.as_uuid()).collect(),
            created_at: g.created_at,
            updated_at: g.updated_at,
        }
    }
}

/// A group's fields; members and organizations replace the old ones.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct GroupBody {
    /// 1 to 100 characters, unique ignoring case.
    pub name: String,
    /// At most 500 characters.
    #[serde(default)]
    pub description: String,
    /// Only someone with access to every organization can turn it on.
    #[serde(default)]
    pub auto_add_organizations: bool,
    #[serde(default)]
    pub member_ids: Vec<Uuid>,
    /// Only organizations you can access yourself can be added.
    #[serde(default)]
    pub organization_ids: Vec<Uuid>,
}

impl GroupBody {
    fn input(&self, extra_member: Option<UserId>) -> Result<GroupInput, model::ValidationError> {
        let mut members = id_set(&self.member_ids, UserId::from_uuid);
        members.extend(extra_member);
        GroupInput::new(
            &self.name,
            &self.description,
            self.auto_add_organizations,
            members,
            id_set(&self.organization_ids, OrganizationId::from_uuid),
        )
    }
}

fn audit<'a>(
    current: &CurrentSession,
    ip: Option<std::net::IpAddr>,
    action: &'a str,
    group: GroupId,
    detail: serde_json::Value,
) -> db::audit::Entry<'a> {
    db::audit::Entry {
        actor_id: Some(current.user().id),
        organization_id: None,
        action,
        resource_type: "group",
        resource_id: Some(group.as_uuid()),
        ip,
        detail,
    }
}

fn name_conflict(e: db::Error) -> ApiError {
    match e {
        db::Error::Conflict(_) => {
            ApiError::conflict("name_taken", "Another group already has this name.")
        }
        other => other.into(),
    }
}

fn detail(g: &Group) -> serde_json::Value {
    serde_json::json!({
        "name": g.name,
        "auto_add_organizations": g.auto_add_organizations,
        "member_ids": g.member_ids,
        "organization_ids": g.organization_ids,
    })
}

/// All groups, by name.
#[utoipa::path(
    get,
    path = "/groups",
    tag = "groups",
    operation_id = "listGroups",
    security(("session" = [])),
    responses(
        (status = OK, description = "The groups", body = [GroupView]),
        (status = FORBIDDEN, description = "Cannot manage groups or users",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    current: CurrentSession,
) -> ApiResult<axum::Json<Vec<GroupView>>> {
    current.authorize(Action::GroupList, Resource::Instance)?;
    let groups = db::groups::list(&state.pool).await?;
    Ok(axum::Json(
        groups.iter().map(|g| group_view(&current, g)).collect(),
    ))
}

/// A group as the actor may see it: without the organizations they cannot
/// access.
fn group_view(current: &CurrentSession, group: &Group) -> GroupView {
    let mut view = GroupView::from(group);
    visible_organization_ids(current, &mut view.organization_ids);
    view
}

/// Create a group. Someone who is not an administrator becomes a member, so
/// they can change it later.
#[utoipa::path(
    post,
    path = "/groups",
    tag = "groups",
    operation_id = "createGroup",
    request_body = GroupBody,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = CREATED, description = "Created", body = GroupView,
            headers(("location" = String, description = "URL of the new group"))),
        (status = FORBIDDEN, description = "Not allowed",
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
    Json(body): Json<GroupBody>,
) -> ApiResult<impl IntoResponse> {
    current.authorize(Action::GroupCreate, Resource::Instance)?;
    let me = (!current.user().role.is_admin()).then_some(current.user().id);
    let input = body.input(me)?;
    authorize_grants(
        &current,
        false,
        input.auto_add_organizations,
        &[],
        &input.organization_ids,
    )?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let group = db::groups::create(&mut tx, &input)
        .await
        .map_err(name_conflict)?;
    db::audit::record(
        &mut *tx,
        &audit(&current, ip, "group.create", group.id, detail(&group)),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, format!("/api/v1/groups/{}", group.id))],
        axum::Json(GroupView::from(&group)),
    ))
}

/// Replace a group's fields, members and organizations.
#[utoipa::path(
    put,
    path = "/groups/{id}",
    tag = "groups",
    operation_id = "updateGroup",
    params(("id" = Uuid, Path, description = "Group id")),
    request_body = GroupBody,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Updated", body = GroupView),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such group",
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
    Json(body): Json<GroupBody>,
) -> ApiResult<axum::Json<GroupView>> {
    let id = GroupId::from_uuid(id);
    current.authorize(Action::GroupUpdate, Resource::Group(id))?;
    let mut input = body.input(None)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    db::groups::lock(&mut *tx, id).await?;
    let before = db::groups::get(&mut *tx, id).await?;
    // What the actor was not shown, a list sent back keeps.
    input
        .organization_ids
        .extend(hidden_organizations(&current, &before.organization_ids));
    authorize_grants(
        &current,
        before.auto_add_organizations,
        input.auto_add_organizations,
        &before.organization_ids,
        &input.organization_ids,
    )?;
    let after = db::groups::update(&mut tx, id, &input)
        .await
        .map_err(name_conflict)?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "group.update",
            id,
            serde_json::json!({ "from": detail(&before), "to": detail(&after) }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(group_view(&current, &after)))
}

/// Delete a group. Its members lose the organizations it gave them.
#[utoipa::path(
    delete,
    path = "/groups/{id}",
    tag = "groups",
    operation_id = "deleteGroup",
    params(("id" = Uuid, Path, description = "Group id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "Deleted"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such group",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn delete(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let id = GroupId::from_uuid(id);
    current.authorize(Action::GroupDelete, Resource::Group(id))?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    db::groups::lock(&mut *tx, id).await?;
    let group = db::groups::get(&mut *tx, id).await?;
    db::groups::delete(&mut *tx, id).await?;
    db::audit::record(
        &mut *tx,
        &audit(&current, ip, "group.delete", id, detail(&group)),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}
