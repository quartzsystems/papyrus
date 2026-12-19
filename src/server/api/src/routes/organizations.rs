// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Client organizations: list, create, get, update, archive; their logos,
//! types and statuses; and each user's favorites and recents.

use axum::{
    body::Body,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::{AppendHeaders, IntoResponse, Response},
};
use db::{PgConnection, organizations::LabelKind};
use model::{
    Address, AddressInput, Avatar, NewOrganization, OffsetDateTime, Organization, OrganizationId,
    OrganizationPatch, OrganizationStatusId, OrganizationTypeId, organization_label_name,
};
use serde::{Deserialize, Deserializer, Serialize};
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

/// An organization type or status.
#[derive(Debug, Serialize, ToSchema)]
pub struct LabelView {
    pub id: Uuid,
    pub name: String,
}

/// A client organization, as the signed-in user sees it.
#[derive(Debug, Serialize, ToSchema)]
pub struct OrganizationView {
    pub id: Uuid,
    /// A shorter id for addresses, such as `/organizations/123456789`.
    pub short_id: i64,
    pub name: String,
    pub short_name: Option<String>,
    #[serde(rename = "type")]
    #[schema(required = true)]
    pub org_type: Option<LabelView>,
    #[schema(required = true)]
    pub status: Option<LabelView>,
    pub description: String,
    /// Where to fetch the logo; changes with the logo. Absent without one.
    #[schema(required = true)]
    pub logo_url: Option<String>,
    /// Whether it is one of your favorites.
    pub favorite: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
    /// Set when the organization is archived.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub archived_at: Option<OffsetDateTime>,
}

/// The URL of an organization's logo as of `updated_at`.
fn logo_url(id: OrganizationId, updated_at: OffsetDateTime) -> String {
    format!(
        "/api/v1/organizations/{id}/logo?v={}",
        updated_at.unix_timestamp_nanos() / 1_000_000
    )
}

impl From<db::organizations::OrganizationRow> for OrganizationView {
    fn from(r: db::organizations::OrganizationRow) -> Self {
        let o = r.organization;
        Self {
            id: o.id.as_uuid(),
            short_id: o.short_id,
            name: o.name,
            short_name: o.short_name,
            org_type: o.type_id.zip(r.type_name).map(|(id, name)| LabelView {
                id: id.as_uuid(),
                name,
            }),
            status: o.status_id.zip(r.status_name).map(|(id, name)| LabelView {
                id: id.as_uuid(),
                name,
            }),
            description: o.description,
            logo_url: o.logo_updated_at.map(|at| logo_url(o.id, at)),
            favorite: r.favorite,
            created_at: o.created_at,
            updated_at: o.updated_at,
            archived_at: o.archived_at,
        }
    }
}

/// A location's name and postal address. Blank optional fields are empty.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct LocationBody {
    pub name: String,
    pub address_1: String,
    #[serde(default)]
    pub address_2: String,
    #[serde(default)]
    pub city: String,
    /// State, province or region.
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub postal_code: String,
    /// ISO 3166-1 alpha-2 code, such as `US`.
    #[serde(default)]
    pub country: Option<String>,
}

impl LocationBody {
    fn address(&self) -> Result<Address, model::ValidationError> {
        Address::new(AddressInput {
            name: &self.name,
            address_1: &self.address_1,
            address_2: &self.address_2,
            city: &self.city,
            region: &self.region,
            postal_code: &self.postal_code,
            country: self.country.as_deref(),
        })
        .map_err(|e| {
            model::ValidationError::new("primary_location", format!("{}: {}", e.field, e.message))
        })
    }
}

impl From<&Address> for LocationBody {
    fn from(a: &Address) -> Self {
        Self {
            name: a.name.clone(),
            address_1: a.address_1.clone(),
            address_2: a.address_2.clone(),
            city: a.city.clone(),
            region: a.region.clone(),
            postal_code: a.postal_code.clone(),
            country: a.country.clone(),
        }
    }
}

/// An organization with its primary location.
#[derive(Debug, Serialize, ToSchema)]
pub struct OrganizationDetail {
    #[serde(flatten)]
    pub organization: OrganizationView,
    #[schema(required = true)]
    pub primary_location: Option<LocationBody>,
    /// How many of its passwords you can see, archived ones left out: for the
    /// sidebar.
    pub password_count: i64,
    /// How many of its documents there are, archived ones left out: for the
    /// sidebar.
    pub document_count: i64,
}

/// One page of organizations.
#[derive(Debug, Serialize, ToSchema)]
pub struct OrganizationPage {
    pub items: Vec<OrganizationView>,
    /// How many organizations match the search.
    pub matching: i64,
    /// How many organizations you can access, without the search.
    pub total: i64,
}

/// The column to sort by.
#[derive(Debug, Clone, Copy, Default, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SortBy {
    #[default]
    Name,
    Type,
    Status,
    /// Your favorites first.
    Favorite,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SortOrder {
    #[default]
    Asc,
    Desc,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListParams {
    /// Words that must each appear in the name, short name, type or status.
    pub q: Option<String>,
    /// Sort column (default name).
    #[param(inline)]
    pub sort: Option<SortBy>,
    /// Sort order (default asc).
    #[param(inline)]
    pub order: Option<SortOrder>,
    /// How many to skip (default 0).
    pub offset: Option<u32>,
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
    pub type_id: Option<Uuid>,
    pub status_id: Option<Uuid>,
    #[serde(default)]
    pub description: String,
    pub primary_location: Option<LocationBody>,
}

/// Partial update: omitted fields are unchanged; `null` clears an optional
/// one. `primary_location` replaces the primary location's address.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateOrganization {
    pub name: Option<String>,
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<String>)]
    pub short_name: Option<Option<String>>,
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<Uuid>)]
    pub type_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<Uuid>)]
    pub status_id: Option<Option<Uuid>>,
    pub description: Option<String>,
    pub primary_location: Option<LocationBody>,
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

/// The organizations the user may access; `None` for all of them.
fn accessible(current: &CurrentSession) -> Option<Vec<OrganizationId>> {
    match &current.access().organizations {
        model::OrganizationAccess::All => None,
        model::OrganizationAccess::Only(orgs) => Some(orgs.iter().copied().collect()),
    }
}

/// Reads an organization id from the path: its id or its short id.
pub(crate) async fn resolve(conn: &mut PgConnection, id: &str) -> ApiResult<OrganizationId> {
    if let Ok(uuid) = id.parse::<Uuid>() {
        return Ok(OrganizationId::from_uuid(uuid));
    }
    let short_id = id.parse::<i64>().map_err(|_| no_such_organization())?;
    db::organizations::id_for_short_id(conn, short_id)
        .await
        .map_err(|e| match e {
            db::Error::NotFound => no_such_organization(),
            other => other.into(),
        })
}

pub(crate) fn no_such_organization() -> ApiError {
    ApiError::not_found("No such organization.")
}

/// Checks `action` on an organization. One the actor cannot access does not
/// exist for them (404, as for passwords they may not see); one they can see
/// but may not act on is 403.
pub(crate) fn authorize_in(
    current: &CurrentSession,
    action: Action,
    org: OrganizationId,
) -> ApiResult<()> {
    current
        .authorize(Action::OrganizationRead, Resource::Organization(org))
        .map_err(|_| no_such_organization())?;
    current.authorize(action, Resource::Organization(org))
}

/// Maps an unknown type or status to a validation error.
fn label_problem(e: db::Error) -> ApiError {
    match e {
        db::Error::Invalid(what) => ApiError::validation(format!("{what}.")),
        other => other.into(),
    }
}

async fn detail(
    conn: &mut PgConnection,
    id: OrganizationId,
    current: &CurrentSession,
) -> ApiResult<OrganizationDetail> {
    let row = db::organizations::row(&mut *conn, id, current.user().id).await?;
    let location: Option<model::Location> =
        db::organizations::primary_location(&mut *conn, id).await?;
    let password_count =
        db::passwords::count_visible(&mut *conn, id, crate::routes::passwords::viewer(current))
            .await?;
    let document_count = db::documents::count(&mut *conn, id).await?;
    Ok(OrganizationDetail {
        organization: OrganizationView::from(row),
        primary_location: location.as_ref().map(|l| LocationBody::from(&l.address)),
        password_count,
        document_count,
    })
}

/// List the organizations you can access, a page at a time.
#[utoipa::path(
    get,
    path = "/organizations",
    tag = "organizations",
    operation_id = "listOrganizations",
    params(ListParams),
    security(("session" = [])),
    responses(
        (status = OK, description = "A page of organizations", body = OrganizationPage),
        (status = BAD_REQUEST, description = "Invalid parameters",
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
    let only = accessible(&current);
    let search = params.q.unwrap_or_default();
    let query = db::organizations::ListQuery {
        viewer: current.user().id,
        only: only.as_deref(),
        search: &search,
        sort: match params.sort.unwrap_or_default() {
            SortBy::Name => db::organizations::Sort::Name,
            SortBy::Type => db::organizations::Sort::Type,
            SortBy::Status => db::organizations::Sort::Status,
            SortBy::Favorite => db::organizations::Sort::Favorite,
        },
        descending: matches!(params.order, Some(SortOrder::Desc)),
        include_archived: params.include_archived.unwrap_or(false),
        offset: i64::from(params.offset.unwrap_or(0)),
        limit: i64::from(limit),
    };
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let page = db::organizations::list(&mut conn, &query).await?;
    Ok(axum::Json(OrganizationPage {
        items: page.rows.into_iter().map(OrganizationView::from).collect(),
        matching: page.matching,
        total: page.total,
    }))
}

/// Create an organization, with its primary location if given.
#[utoipa::path(
    post,
    path = "/organizations",
    tag = "organizations",
    operation_id = "createOrganization",
    request_body = CreateOrganization,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = CREATED, description = "Created", body = OrganizationDetail,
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
    let new = NewOrganization::new(&body.name, body.short_name.as_deref())?.with_details(
        body.type_id.map(OrganizationTypeId::from_uuid),
        body.status_id.map(OrganizationStatusId::from_uuid),
        &body.description,
    )?;
    let address = body
        .primary_location
        .as_ref()
        .map(LocationBody::address)
        .transpose()?;

    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    db::organizations::check_offered(&mut tx, new.type_id, new.status_id)
        .await
        .map_err(label_problem)?;
    let org = db::organizations::create(&mut tx, &new)
        .await
        .map_err(label_problem)?;
    db::organizations::add_to_auto_groups(&mut *tx, org.id).await?;
    if let Some(address) = &address {
        db::organizations::set_primary_location(&mut tx, org.id, address).await?;
    }
    db::organizations::record_visit(&mut tx, current.user().id, org.id).await?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "organization.create",
            org.id,
            serde_json::json!({
                "name": org.name,
                "short_name": org.short_name,
                "type_id": org.type_id,
                "status_id": org.status_id,
                "primary_location": address.as_ref().map(|a| &a.name),
            }),
        ),
    )
    .await?;
    let view = detail(&mut tx, org.id, &current).await?;
    tx.commit().await.map_err(ApiError::internal)?;

    Ok((
        StatusCode::CREATED,
        AppendHeaders([(
            header::LOCATION,
            format!("/api/v1/organizations/{}", org.id),
        )]),
        axum::Json(view),
    ))
}

/// Get one organization, by id or short id. Counts as opening it: it goes to
/// the top of your recents.
#[utoipa::path(
    get,
    path = "/organizations/{id}",
    tag = "organizations",
    operation_id = "getOrganization",
    params(("id" = String, Path, description = "Organization id or short id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The organization", body = OrganizationDetail),
        (status = NOT_FOUND, description = "No such organization",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn get(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<String>,
) -> ApiResult<axum::Json<OrganizationDetail>> {
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let id = resolve(&mut tx, &id).await?;
    authorize_in(&current, Action::OrganizationRead, id)?;
    let view = detail(&mut tx, id, &current).await?;
    if view.organization.archived_at.is_none() {
        db::organizations::record_visit(&mut tx, current.user().id, id).await?;
    }
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(view))
}

/// Update an organization.
#[utoipa::path(
    patch,
    path = "/organizations/{id}",
    tag = "organizations",
    operation_id = "updateOrganization",
    params(("id" = Uuid, Path, description = "Organization id")),
    request_body = UpdateOrganization,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Updated", body = OrganizationDetail),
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
) -> ApiResult<axum::Json<OrganizationDetail>> {
    let id = OrganizationId::from_uuid(id);
    authorize_in(&current, Action::OrganizationUpdate, id)?;
    let patch = OrganizationPatch::new(
        body.name.as_deref(),
        body.short_name.as_ref().map(|s| s.as_deref()),
    )?
    .with_details(
        body.type_id.map(|t| t.map(OrganizationTypeId::from_uuid)),
        body.status_id
            .map(|s| s.map(OrganizationStatusId::from_uuid)),
        body.description.as_deref(),
    )?;
    let address = body
        .primary_location
        .as_ref()
        .map(LocationBody::address)
        .transpose()?;

    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let before = db::organizations::get_for_update(&mut *tx, id).await?;
    if before.is_archived() {
        return Err(ApiError::conflict(
            "archived",
            "Archived organizations cannot be changed.",
        ));
    }
    let next = patch.apply(&before);
    // An archived type or status stays where it is, but cannot be newly picked.
    db::organizations::check_offered(
        &mut tx,
        next.type_id.filter(|t| before.type_id != Some(*t)),
        next.status_id.filter(|s| before.status_id != Some(*s)),
    )
    .await
    .map_err(label_problem)?;
    let mut changes = serde_json::Map::new();
    if next != before {
        let after = db::organizations::update(&mut tx, &next)
            .await
            .map_err(label_problem)?;
        changes = organization_changes(&before, &after);
    }
    if let Some(address) = &address {
        let old = db::organizations::primary_location(&mut *tx, id).await?;
        if old.as_ref().map(|l| &l.address) != Some(address) {
            db::organizations::set_primary_location(&mut tx, id, address).await?;
            changes.insert(
                "primary_location".into(),
                serde_json::json!({
                    "from": old.map(|l| LocationBody::from(&l.address)),
                    "to": LocationBody::from(address),
                }),
            );
        }
    }
    if !changes.is_empty() {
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
    }
    let view = detail(&mut tx, id, &current).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(view))
}

fn organization_changes(
    before: &Organization,
    after: &Organization,
) -> serde_json::Map<String, serde_json::Value> {
    let mut changes = serde_json::Map::new();
    let mut note = |field: &str, from: serde_json::Value, to: serde_json::Value| {
        if from != to {
            changes.insert(field.into(), serde_json::json!({ "from": from, "to": to }));
        }
    };
    note(
        "name",
        before.name.clone().into(),
        after.name.clone().into(),
    );
    note(
        "short_name",
        serde_json::json!(before.short_name),
        serde_json::json!(after.short_name),
    );
    note(
        "type_id",
        serde_json::json!(before.type_id),
        serde_json::json!(after.type_id),
    );
    note(
        "status_id",
        serde_json::json!(before.status_id),
        serde_json::json!(after.status_id),
    );
    note(
        "description",
        before.description.clone().into(),
        after.description.clone().into(),
    );
    changes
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
        (status = OK, description = "Archived", body = OrganizationDetail),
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
) -> ApiResult<axum::Json<OrganizationDetail>> {
    let id = OrganizationId::from_uuid(id);
    authorize_in(&current, Action::OrganizationArchive, id)?;

    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let before = db::organizations::get_for_update(&mut *tx, id).await?;
    if before.is_archived() {
        return Err(ApiError::conflict(
            "already_archived",
            "The organization is already archived.",
        ));
    }
    db::organizations::archive(&mut tx, id).await?;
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
    let view = detail(&mut tx, id, &current).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(view))
}

// Logos.

/// An organization's logo. The URL comes from `logo_url` and changes with the
/// logo, so the response may be cached for good.
#[utoipa::path(
    get,
    path = "/organizations/{id}/logo",
    tag = "organizations",
    operation_id = "getOrganizationLogo",
    params(("id" = Uuid, Path, description = "Organization id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The logo",
            content(
                (Vec<u8> = "image/png"),
                (Vec<u8> = "image/jpeg"),
                (Vec<u8> = "image/webp"),
            )),
        (status = NOT_FOUND, description = "No such organization, or it has no logo",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn logo(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<Response> {
    let id = OrganizationId::from_uuid(id);
    authorize_in(&current, Action::OrganizationRead, id)?;
    let stored = db::organizations::logo(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::not_found("This organization has no logo."))?;
    Ok((
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static(stored.format.content_type()),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, max-age=31536000, immutable"),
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

/// Set or replace an organization's logo. The body is the image itself: PNG,
/// JPEG or WebP, at most 512 KiB. The format is read from the file.
#[utoipa::path(
    put,
    path = "/organizations/{id}/logo",
    tag = "organizations",
    operation_id = "setOrganizationLogo",
    params(("id" = Uuid, Path, description = "Organization id")),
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
        (status = OK, description = "The organization, with the new logo_url", body = OrganizationDetail),
        (status = CONFLICT, description = "The organization is archived",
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
    Path(id): Path<Uuid>,
    body: Body,
) -> ApiResult<axum::Json<OrganizationDetail>> {
    let id = OrganizationId::from_uuid(id);
    authorize_in(&current, Action::OrganizationUpdate, id)?;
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
    if db::organizations::get_for_update(&mut *tx, id)
        .await?
        .is_archived()
    {
        return Err(ApiError::conflict(
            "archived",
            "Archived organizations cannot be changed.",
        ));
    }
    db::organizations::set_logo(&mut *tx, id, &image).await?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "organization.logo_set",
            id,
            serde_json::json!({
                "content_type": image.format().content_type(),
                "bytes": image.data().len(),
            }),
        ),
    )
    .await?;
    let view = detail(&mut tx, id, &current).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(view))
}

/// Remove an organization's logo. Succeeds whether or not it had one.
#[utoipa::path(
    delete,
    path = "/organizations/{id}/logo",
    tag = "organizations",
    operation_id = "removeOrganizationLogo",
    params(("id" = Uuid, Path, description = "Organization id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "The organization has no logo"),
        (status = NOT_FOUND, description = "No such organization",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn remove_logo(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let id = OrganizationId::from_uuid(id);
    authorize_in(&current, Action::OrganizationUpdate, id)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    db::organizations::get_for_update(&mut *tx, id).await?;
    if db::organizations::remove_logo(&mut *tx, id).await? {
        db::audit::record(
            &mut *tx,
            &audit(
                &current,
                ip,
                "organization.logo_remove",
                id,
                serde_json::json!({}),
            ),
        )
        .await?;
    }
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}

// Favorites and recents.

async fn set_favorite(
    state: &AppState,
    ip: Option<std::net::IpAddr>,
    current: &CurrentSession,
    id: Uuid,
    favorite: bool,
) -> ApiResult<StatusCode> {
    let id = OrganizationId::from_uuid(id);
    authorize_in(current, Action::OrganizationFavorite, id)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    db::organizations::get(&mut *tx, id).await?;
    if db::organizations::set_favorite(&mut *tx, current.user().id, id, favorite).await? {
        db::audit::record(
            &mut *tx,
            &audit(
                current,
                ip,
                if favorite {
                    "organization.favorite"
                } else {
                    "organization.unfavorite"
                },
                id,
                serde_json::json!({}),
            ),
        )
        .await?;
    }
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Add an organization to your favorites.
#[utoipa::path(
    put,
    path = "/organizations/{id}/favorite",
    tag = "organizations",
    operation_id = "favoriteOrganization",
    params(("id" = Uuid, Path, description = "Organization id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "It is a favorite"),
        (status = NOT_FOUND, description = "No such organization",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn favorite(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    set_favorite(&state, ip, &current, id, true).await
}

/// Take an organization out of your favorites.
#[utoipa::path(
    delete,
    path = "/organizations/{id}/favorite",
    tag = "organizations",
    operation_id = "unfavoriteOrganization",
    params(("id" = Uuid, Path, description = "Organization id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "It is not a favorite"),
        (status = NOT_FOUND, description = "No such organization",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn unfavorite(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    set_favorite(&state, ip, &current, id, false).await
}

/// An organization in your recents or favorites.
#[derive(Debug, Serialize, ToSchema)]
pub struct ShortcutView {
    pub id: Uuid,
    pub short_id: i64,
    pub name: String,
    #[schema(required = true)]
    pub logo_url: Option<String>,
}

impl From<db::organizations::Shortcut> for ShortcutView {
    fn from(s: db::organizations::Shortcut) -> Self {
        Self {
            id: s.id.as_uuid(),
            short_id: s.short_id,
            logo_url: s.logo_updated_at.map(|at| logo_url(s.id, at)),
            name: s.name,
        }
    }
}

/// Your recently opened organizations and your favorites.
#[derive(Debug, Serialize, ToSchema)]
pub struct Shortcuts {
    /// Newest first.
    pub recents: Vec<ShortcutView>,
    /// By name.
    pub favorites: Vec<ShortcutView>,
}

/// Your recently opened organizations, newest first, and your favorites, by
/// name.
#[utoipa::path(
    get,
    path = "/organizations/shortcuts",
    tag = "organizations",
    operation_id = "organizationShortcuts",
    security(("session" = [])),
    responses(
        (status = OK, description = "Recents and favorites", body = Shortcuts),
    )
)]
pub async fn shortcuts(
    State(state): State<AppState>,
    current: CurrentSession,
) -> ApiResult<axum::Json<Shortcuts>> {
    current.authorize(Action::OrganizationList, Resource::Instance)?;
    let only = accessible(&current);
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let (recents, favorites) =
        db::organizations::shortcuts(&mut conn, current.user().id, only.as_deref()).await?;
    Ok(axum::Json(Shortcuts {
        recents: recents.into_iter().map(ShortcutView::from).collect(),
        favorites: favorites.into_iter().map(ShortcutView::from).collect(),
    }))
}

// Types and statuses.

/// An organization type or status still offered, with how many organizations
/// (not archived) have it.
#[derive(Debug, Serialize, ToSchema)]
pub struct LabelSummary {
    pub id: Uuid,
    pub name: String,
    pub organization_count: i64,
}

impl From<db::organizations::Label> for LabelSummary {
    fn from(l: db::organizations::Label) -> Self {
        Self {
            id: l.id,
            name: l.name,
            organization_count: l.organization_count,
        }
    }
}

/// The name of a new organization type or status, or a new name for one.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct LabelName {
    pub name: String,
}

/// Records a change to a type or status, such as `organization_type.rename`.
async fn record_label_change(
    conn: &mut PgConnection,
    current: &CurrentSession,
    ip: Option<std::net::IpAddr>,
    kind: LabelKind,
    verb: &str,
    id: Uuid,
    detail: serde_json::Value,
) -> ApiResult<()> {
    let resource_type = match kind {
        LabelKind::Type => "organization_type",
        LabelKind::Status => "organization_status",
    };
    let action = format!("{resource_type}.{verb}");
    db::audit::record(
        conn,
        &db::audit::Entry {
            actor_id: Some(current.user().id),
            organization_id: None,
            action: &action,
            resource_type,
            resource_id: Some(id),
            ip,
            detail,
        },
    )
    .await?;
    Ok(())
}

fn label_change_problem(e: db::Error) -> ApiError {
    match e {
        db::Error::Conflict(_) => ApiError::conflict("name_taken", "That name is already in use."),
        db::Error::NotFound => ApiError::not_found("No such type or status."),
        other => other.into(),
    }
}

async fn list_labels(
    state: &AppState,
    current: &CurrentSession,
    kind: LabelKind,
) -> ApiResult<axum::Json<Vec<LabelSummary>>> {
    current.authorize(Action::OrganizationList, Resource::Instance)?;
    let labels = db::organizations::labels(&state.pool, kind).await?;
    Ok(axum::Json(
        labels.into_iter().map(LabelSummary::from).collect(),
    ))
}

async fn create_label(
    state: &AppState,
    ip: Option<std::net::IpAddr>,
    current: &CurrentSession,
    kind: LabelKind,
    body: &LabelName,
) -> ApiResult<(StatusCode, axum::Json<LabelSummary>)> {
    current.authorize(Action::OrganizationLabelCreate, Resource::Instance)?;
    let name = organization_label_name(&body.name)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let label = db::organizations::create_label(&mut *tx, kind, &name)
        .await
        .map_err(label_change_problem)?;
    record_label_change(
        &mut tx,
        current,
        ip,
        kind,
        "create",
        label.id,
        serde_json::json!({ "name": label.name }),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((StatusCode::CREATED, axum::Json(label.into())))
}

async fn rename_label(
    state: &AppState,
    ip: Option<std::net::IpAddr>,
    current: &CurrentSession,
    kind: LabelKind,
    id: Uuid,
    body: &LabelName,
) -> ApiResult<axum::Json<LabelSummary>> {
    current.authorize(Action::OrganizationLabelManage, Resource::Instance)?;
    let name = organization_label_name(&body.name)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let old = db::organizations::rename_label(&mut tx, kind, id, &name)
        .await
        .map_err(label_change_problem)?;
    if old != name {
        record_label_change(
            &mut tx,
            current,
            ip,
            kind,
            "rename",
            id,
            serde_json::json!({ "name": { "from": old, "to": name } }),
        )
        .await?;
    }
    let label = db::organizations::labels(&mut *tx, kind)
        .await?
        .into_iter()
        .find(|l| l.id == id)
        .ok_or_else(|| ApiError::not_found("No such type or status."))?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(label.into()))
}

async fn archive_label(
    state: &AppState,
    ip: Option<std::net::IpAddr>,
    current: &CurrentSession,
    kind: LabelKind,
    id: Uuid,
) -> ApiResult<StatusCode> {
    current.authorize(Action::OrganizationLabelManage, Resource::Instance)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let name = db::organizations::archive_label(&mut tx, kind, id)
        .await
        .map_err(label_change_problem)?;
    record_label_change(
        &mut tx,
        current,
        ip,
        kind,
        "archive",
        id,
        serde_json::json!({ "name": name }),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Every organization type still offered, by name, with how many
/// organizations have it.
#[utoipa::path(
    get,
    path = "/organization-types",
    tag = "organizations",
    operation_id = "listOrganizationTypes",
    security(("session" = [])),
    responses((status = OK, description = "The types", body = Vec<LabelSummary>))
)]
pub async fn list_types(
    State(state): State<AppState>,
    current: CurrentSession,
) -> ApiResult<axum::Json<Vec<LabelSummary>>> {
    list_labels(&state, &current, LabelKind::Type).await
}

/// Add an organization type.
#[utoipa::path(
    post,
    path = "/organization-types",
    tag = "organizations",
    operation_id = "createOrganizationType",
    request_body = LabelName,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = CREATED, description = "Created", body = LabelSummary),
        (status = CONFLICT, description = "The name is taken",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid name",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create_type(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Json(body): Json<LabelName>,
) -> ApiResult<(StatusCode, axum::Json<LabelSummary>)> {
    create_label(&state, ip, &current, LabelKind::Type, &body).await
}

/// Rename an organization type. Organizations that have it show the new name.
#[utoipa::path(
    patch,
    path = "/organization-types/{id}",
    tag = "organizations",
    operation_id = "renameOrganizationType",
    params(("id" = Uuid, Path, description = "Type id")),
    request_body = LabelName,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Renamed", body = LabelSummary),
        (status = NOT_FOUND, description = "No such type, or it is archived",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The name is taken",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid name",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn rename_type(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
    Json(body): Json<LabelName>,
) -> ApiResult<axum::Json<LabelSummary>> {
    rename_label(&state, ip, &current, LabelKind::Type, id, &body).await
}

/// Archive an organization type. It is no longer offered for new choices;
/// organizations that have it keep it.
#[utoipa::path(
    post,
    path = "/organization-types/{id}/archive",
    tag = "organizations",
    operation_id = "archiveOrganizationType",
    params(("id" = Uuid, Path, description = "Type id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "Archived"),
        (status = NOT_FOUND, description = "No such type, or it is already archived",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn archive_type(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    archive_label(&state, ip, &current, LabelKind::Type, id).await
}

/// Every organization status still offered, by name, with how many
/// organizations have it.
#[utoipa::path(
    get,
    path = "/organization-statuses",
    tag = "organizations",
    operation_id = "listOrganizationStatuss",
    security(("session" = [])),
    responses((status = OK, description = "The statuses", body = Vec<LabelSummary>))
)]
pub async fn list_statuses(
    State(state): State<AppState>,
    current: CurrentSession,
) -> ApiResult<axum::Json<Vec<LabelSummary>>> {
    list_labels(&state, &current, LabelKind::Status).await
}

/// Add an organization status.
#[utoipa::path(
    post,
    path = "/organization-statuses",
    tag = "organizations",
    operation_id = "createOrganizationStatus",
    request_body = LabelName,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = CREATED, description = "Created", body = LabelSummary),
        (status = CONFLICT, description = "The name is taken",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid name",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create_status(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Json(body): Json<LabelName>,
) -> ApiResult<(StatusCode, axum::Json<LabelSummary>)> {
    create_label(&state, ip, &current, LabelKind::Status, &body).await
}

/// Rename an organization status. Organizations that have it show the new name.
#[utoipa::path(
    patch,
    path = "/organization-statuses/{id}",
    tag = "organizations",
    operation_id = "renameOrganizationStatus",
    params(("id" = Uuid, Path, description = "Status id")),
    request_body = LabelName,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Renamed", body = LabelSummary),
        (status = NOT_FOUND, description = "No such status, or it is archived",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The name is taken",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid name",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn rename_status(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
    Json(body): Json<LabelName>,
) -> ApiResult<axum::Json<LabelSummary>> {
    rename_label(&state, ip, &current, LabelKind::Status, id, &body).await
}

/// Archive an organization status. It is no longer offered for new choices;
/// organizations that have it keep it.
#[utoipa::path(
    post,
    path = "/organization-statuses/{id}/archive",
    tag = "organizations",
    operation_id = "archiveOrganizationStatus",
    params(("id" = Uuid, Path, description = "Status id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "Archived"),
        (status = NOT_FOUND, description = "No such status, or it is already archived",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn archive_status(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    archive_label(&state, ip, &current, LabelKind::Status, id).await
}
