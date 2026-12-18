// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Client organizations: list, create, get, update, archive.

use axum::{
    extract::State,
    http::{StatusCode, header},
    response::{AppendHeaders, IntoResponse},
};
use model::{NewOrganization, Organization, OrganizationId, OrganizationPatch};
use serde::{Deserialize, Deserializer, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use authz::{Action, Resource};

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::{Json, Path, Query},
    session::{ClientIp, CurrentSession},
};

const DEFAULT_LIMIT: u32 = 50;
const MAX_LIMIT: u32 = 200;

/// A client organization.
#[derive(Debug, Serialize, ToSchema)]
pub struct OrganizationView {
    pub id: Uuid,
    pub name: String,
    pub short_name: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
    /// Set when the organization is archived.
    #[serde(with = "time::serde::rfc3339::option")]
    pub archived_at: Option<OffsetDateTime>,
}

impl From<&Organization> for OrganizationView {
    fn from(o: &Organization) -> Self {
        Self {
            id: o.id.as_uuid(),
            name: o.name.clone(),
            short_name: o.short_name.clone(),
            created_at: o.created_at,
            updated_at: o.updated_at,
            archived_at: o.archived_at,
        }
    }
}

/// One page of organizations.
#[derive(Debug, Serialize, ToSchema)]
pub struct OrganizationPage {
    pub items: Vec<OrganizationView>,
    /// Pass as `cursor` to fetch the next page; absent on the last page.
    pub next_cursor: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListParams {
    /// `next_cursor` from the previous page.
    pub cursor: Option<String>,
    /// Page size, 1 to 200 (default 50).
    pub limit: Option<u32>,
    /// Include archived organizations (default false).
    pub include_archived: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateOrganization {
    pub name: String,
    pub short_name: Option<String>,
}

/// Partial update: omitted fields are unchanged; `short_name: null` clears it.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateOrganization {
    pub name: Option<String>,
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<String>)]
    pub short_name: Option<Option<String>>,
}

/// Distinguishes an explicit `null` (`Some(None)`) from an absent field (`None`).
fn present<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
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

/// List the organizations you can access, oldest first.
#[utoipa::path(
    get,
    path = "/organizations",
    tag = "organizations",
    operation_id = "listOrganizations",
    params(ListParams),
    security(("session" = [])),
    responses(
        (status = OK, description = "A page of organizations", body = OrganizationPage),
        (status = BAD_REQUEST, description = "Invalid cursor or limit",
            body = Problem, content_type = "application/problem+json"),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    current: CurrentSession,
    Query(params): Query<ListParams>,
) -> ApiResult<axum::Json<OrganizationPage>> {
    current.authorize(Action::OrganizationList, Resource::Instance)?;

    let limit = params.limit.unwrap_or(DEFAULT_LIMIT);
    if !(1..=MAX_LIMIT).contains(&limit) {
        return Err(ApiError::bad_request(format!(
            "limit must be between 1 and {MAX_LIMIT}"
        )));
    }
    let after = params
        .cursor
        .as_deref()
        .filter(|c| !c.is_empty())
        .map(|c| {
            c.parse::<OrganizationId>().map_err(|_| {
                ApiError::new(
                    StatusCode::BAD_REQUEST,
                    "invalid_cursor",
                    "The cursor is invalid.",
                )
            })
        })
        .transpose()?;

    // Only the organizations the user can access.
    let only: Option<Vec<OrganizationId>> = match &current.access().organizations {
        model::OrganizationAccess::All => None,
        model::OrganizationAccess::Only(orgs) => Some(orgs.iter().copied().collect()),
    };
    // Fetch one extra row to learn whether another page exists.
    let mut rows = db::organizations::list(
        &state.pool,
        after,
        i64::from(limit) + 1,
        params.include_archived.unwrap_or(false),
        only.as_deref(),
    )
    .await?;
    let more = rows.len() > limit as usize;
    rows.truncate(limit as usize);
    let next_cursor = more
        .then(|| rows.last().map(|o| o.id.to_string()))
        .flatten();

    Ok(axum::Json(OrganizationPage {
        items: rows.iter().map(OrganizationView::from).collect(),
        next_cursor,
    }))
}

/// Create an organization.
#[utoipa::path(
    post,
    path = "/organizations",
    tag = "organizations",
    operation_id = "createOrganization",
    request_body = CreateOrganization,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = CREATED, description = "Created", body = OrganizationView,
            headers(("location" = String, description = "URL of the new organization"))),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid input",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Json(body): Json<CreateOrganization>,
) -> ApiResult<impl IntoResponse> {
    current.authorize(Action::OrganizationCreate, Resource::Instance)?;
    let new = NewOrganization::new(&body.name, body.short_name.as_deref())?;

    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let org = db::organizations::create(&mut *tx, &new).await?;
    db::organizations::add_to_auto_groups(&mut *tx, org.id).await?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "organization.create",
            org.id,
            serde_json::json!({ "name": org.name, "short_name": org.short_name }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;

    Ok((
        StatusCode::CREATED,
        AppendHeaders([(
            header::LOCATION,
            format!("/api/v1/organizations/{}", org.id),
        )]),
        axum::Json(OrganizationView::from(&org)),
    ))
}

/// Get one organization.
#[utoipa::path(
    get,
    path = "/organizations/{id}",
    tag = "organizations",
    operation_id = "getOrganization",
    params(("id" = Uuid, Path, description = "Organization id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The organization", body = OrganizationView),
        (status = NOT_FOUND, description = "No such organization",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn get(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<axum::Json<OrganizationView>> {
    let id = OrganizationId::from_uuid(id);
    current.authorize(Action::OrganizationRead, Resource::Organization(id))?;
    let org = db::organizations::get(&state.pool, id).await?;
    Ok(axum::Json(OrganizationView::from(&org)))
}

/// Update an organization's name or short name.
#[utoipa::path(
    patch,
    path = "/organizations/{id}",
    tag = "organizations",
    operation_id = "updateOrganization",
    params(("id" = Uuid, Path, description = "Organization id")),
    request_body = UpdateOrganization,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Updated", body = OrganizationView),
        (status = NOT_FOUND, description = "No such organization",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The organization is archived",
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
    Json(body): Json<UpdateOrganization>,
) -> ApiResult<axum::Json<OrganizationView>> {
    let id = OrganizationId::from_uuid(id);
    current.authorize(Action::OrganizationUpdate, Resource::Organization(id))?;
    let patch = OrganizationPatch::new(
        body.name.as_deref(),
        body.short_name.as_ref().map(|s| s.as_deref()),
    )?;

    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let before = db::organizations::get_for_update(&mut *tx, id).await?;
    if before.is_archived() {
        return Err(ApiError::conflict(
            "archived",
            "Archived organizations cannot be changed.",
        ));
    }
    let next = patch.apply(&before);
    if next == before {
        return Ok(axum::Json(OrganizationView::from(&before)));
    }
    let after = db::organizations::update(&mut *tx, &next).await?;

    let mut changes = serde_json::Map::new();
    if before.name != after.name {
        changes.insert(
            "name".into(),
            serde_json::json!({ "from": before.name, "to": after.name }),
        );
    }
    if before.short_name != after.short_name {
        changes.insert(
            "short_name".into(),
            serde_json::json!({ "from": before.short_name, "to": after.short_name }),
        );
    }
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "organization.update",
            id,
            serde_json::Value::Object(changes),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(OrganizationView::from(&after)))
}

/// Archive an organization. Archived organizations are kept, hidden from lists
/// by default, and read-only.
#[utoipa::path(
    post,
    path = "/organizations/{id}/archive",
    tag = "organizations",
    operation_id = "archiveOrganization",
    params(("id" = Uuid, Path, description = "Organization id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Archived", body = OrganizationView),
        (status = NOT_FOUND, description = "No such organization",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Already archived",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn archive(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<axum::Json<OrganizationView>> {
    let id = OrganizationId::from_uuid(id);
    current.authorize(Action::OrganizationArchive, Resource::Organization(id))?;

    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let before = db::organizations::get_for_update(&mut *tx, id).await?;
    if before.is_archived() {
        return Err(ApiError::conflict(
            "already_archived",
            "The organization is already archived.",
        ));
    }
    let org = db::organizations::archive(&mut *tx, id).await?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "organization.archive",
            id,
            serde_json::json!({}),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(OrganizationView::from(&org)))
}
