// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! An organization's home page: its Quick Notes, its dashboard and its
//! activity feed.

use axum::extract::State;
use db::home::{HomeItem, Scope, ViewedKind};
use model::{OffsetDateTime, OrganizationId};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use authz::{Action, Resource};

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::{Json, Path, Query},
    routes::organizations::{authorize_in, resolve},
    session::{ClientIp, CurrentSession},
    views::avatar_url,
};

/// How many items each of the dashboard's lists shows.
const LIST_LIMIT: i64 = 5;
const ACTIVITY_DEFAULT: u32 = 20;
const ACTIVITY_MAX: u32 = 100;

/// A password or a document.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum HomeItemKind {
    Password,
    Document,
}

impl From<ViewedKind> for HomeItemKind {
    fn from(k: ViewedKind) -> Self {
        match k {
            ViewedKind::Password => Self::Password,
            ViewedKind::Document => Self::Document,
        }
    }
}

/// A password or document in one of the dashboard's lists.
#[derive(Debug, Serialize, ToSchema)]
pub struct HomeItemView {
    pub kind: HomeItemKind,
    pub id: Uuid,
    /// The nine-digit id its page is addressed by.
    pub short_id: i64,
    pub name: String,
}

impl From<HomeItem> for HomeItemView {
    fn from(i: HomeItem) -> Self {
        Self {
            kind: i.kind.into(),
            id: i.id,
            short_id: i.short_id,
            name: i.name,
        }
    }
}

fn items(list: Vec<HomeItem>) -> Vec<HomeItemView> {
    list.into_iter().map(HomeItemView::from).collect()
}

/// How strong the passwords you can see are.
#[derive(Debug, Serialize, ToSchema)]
pub struct StrengthSummary {
    /// How many are Very Weak, Weak, Fair, Strong and Very Strong, in that
    /// order.
    pub counts: Vec<i64>,
    /// All of them, those without a stored value included.
    pub total: i64,
}

/// How well kept the documentation is.
#[derive(Debug, Serialize, ToSchema)]
pub struct HealthSummary {
    /// Passwords and documents nobody has opened.
    pub not_viewed: i64,
    /// Passwords and documents not changed in a year.
    pub stale: i64,
}

/// A location, for the dashboard's list.
#[derive(Debug, Serialize, ToSchema)]
pub struct HomeLocation {
    pub id: Uuid,
    pub name: String,
}

/// An organization's home page. A part you may not read is null, or empty.
#[derive(Debug, Serialize, ToSchema)]
pub struct OrganizationHome {
    /// What everyone working for it should know first, in Markdown; null if
    /// you may not read its documentation.
    #[schema(required = true)]
    pub quick_notes: Option<String>,
    /// Whether you may change the Quick Notes.
    pub can_edit_quick_notes: bool,
    /// Null if you may not see its passwords.
    #[schema(required = true)]
    pub password_strength: Option<StrengthSummary>,
    pub health: HealthSummary,
    /// What you opened lately, newest first.
    pub recently_viewed: Vec<HomeItemView>,
    /// What was changed lately, newest first.
    pub recently_updated: Vec<HomeItemView>,
    /// The passwords opened most.
    pub popular_passwords: Vec<HomeItemView>,
    /// The primary location first, then by name.
    pub locations: Vec<HomeLocation>,
}

/// What of an organization's passwords and documents the session may see.
fn scope(current: &CurrentSession, org: OrganizationId) -> Scope {
    Scope {
        viewer: crate::routes::passwords::viewer(current),
        passwords: current
            .authorize(Action::PasswordRead, Resource::Organization(org))
            .is_ok(),
        documents: current
            .authorize(Action::DocumentRead, Resource::Organization(org))
            .is_ok(),
    }
}

/// An organization's home page: Quick Notes and dashboard.
#[utoipa::path(
    get,
    path = "/organizations/{id}/home",
    tag = "organizations",
    operation_id = "getOrganizationHome",
    params(("id" = String, Path, description = "Organization id or short id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The home page", body = OrganizationHome),
        (status = NOT_FOUND, description = "No such organization",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn get(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<String>,
) -> ApiResult<axum::Json<OrganizationHome>> {
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let org = resolve(&mut conn, &id).await?;
    authorize_in(&current, Action::OrganizationRead, org)?;
    let scope = scope(&current, org);
    let archived = db::organizations::get(&mut *conn, org).await?.is_archived();

    let quick_notes = if scope.documents {
        Some(db::home::quick_notes(&mut *conn, org).await?)
    } else {
        None
    };
    let can_edit_quick_notes = !archived
        && current
            .authorize(Action::DocumentUpdate, Resource::Organization(org))
            .is_ok();
    let password_strength = if scope.passwords {
        let s = db::home::strengths(&mut *conn, org, scope.viewer).await?;
        Some(StrengthSummary {
            counts: s.counts.to_vec(),
            total: s.total,
        })
    } else {
        None
    };
    let health = db::home::health(&mut *conn, org, scope).await?;
    let popular_passwords = if scope.passwords {
        db::home::popular_passwords(&mut *conn, org, scope.viewer, LIST_LIMIT).await?
    } else {
        Vec::new()
    };
    Ok(axum::Json(OrganizationHome {
        quick_notes,
        can_edit_quick_notes,
        password_strength,
        health: HealthSummary {
            not_viewed: health.not_viewed,
            stale: health.stale,
        },
        recently_viewed: items(
            db::home::recently_viewed(&mut *conn, org, scope, LIST_LIMIT).await?,
        ),
        recently_updated: items(
            db::home::recently_updated(&mut *conn, org, scope, LIST_LIMIT).await?,
        ),
        popular_passwords: items(popular_passwords),
        locations: db::home::locations(&mut *conn, org, LIST_LIMIT)
            .await?
            .into_iter()
            .map(|(id, name)| HomeLocation { id, name })
            .collect(),
    }))
}

/// New Quick Notes.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct QuickNotesBody {
    /// Markdown, at most 20,000 characters; empty to have none.
    pub quick_notes: String,
}

/// Replace an organization's Quick Notes.
#[utoipa::path(
    put,
    path = "/organizations/{id}/quick-notes",
    tag = "organizations",
    operation_id = "setQuickNotes",
    params(("id" = Uuid, Path, description = "Organization id")),
    request_body = QuickNotesBody,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Saved", body = QuickNotesBody),
        (status = NOT_FOUND, description = "No such organization",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The organization is archived",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Too long",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn set_quick_notes(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
    Json(body): Json<QuickNotesBody>,
) -> ApiResult<axum::Json<QuickNotesBody>> {
    let org = OrganizationId::from_uuid(id);
    authorize_in(&current, Action::DocumentUpdate, org)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    if db::organizations::get_for_update(&mut *tx, org)
        .await?
        .is_archived()
    {
        return Err(ApiError::conflict(
            "archived",
            "The organization is archived; its Quick Notes cannot be changed.",
        ));
    }
    let changed = db::home::set_quick_notes(&mut *tx, org, &body.quick_notes)
        .await
        .map_err(|e| match e {
            db::Error::Invalid(what) => ApiError::validation(format!("quick_notes: {what}.")),
            other => other.into(),
        })?;
    if changed {
        db::audit::record(
            &mut *tx,
            &db::audit::Entry {
                actor_id: Some(current.user().id),
                organization_id: Some(org),
                action: "organization.quick_notes_update",
                resource_type: "organization",
                resource_id: Some(org.as_uuid()),
                ip,
                detail: serde_json::json!({}),
            },
        )
        .await?;
    }
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(body))
}

/// How many of the latest changes to list.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ActivityParams {
    /// 1 to 100; 20 by default.
    pub limit: Option<u32>,
}

/// Who changed something, and what.
#[derive(Debug, Serialize, ToSchema)]
pub struct ActivityEntry {
    pub id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    /// The audit action, such as `password.update`.
    pub action: String,
    /// The actor's name, or their email without one; null if they are gone.
    #[schema(required = true)]
    pub actor_name: Option<String>,
    #[schema(required = true)]
    pub actor_avatar_url: Option<String>,
    /// The password or document changed, as it is now; null for the
    /// organization itself.
    #[schema(required = true)]
    pub item: Option<HomeItemView>,
}

/// An organization's latest changes, newest first: to its passwords and
/// documents you may see, and to itself.
#[utoipa::path(
    get,
    path = "/organizations/{id}/activity",
    tag = "organizations",
    operation_id = "organizationActivity",
    params(("id" = String, Path, description = "Organization id or short id"), ActivityParams),
    security(("session" = [])),
    responses(
        (status = OK, description = "The latest changes", body = Vec<ActivityEntry>),
        (status = NOT_FOUND, description = "No such organization",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn activity(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<String>,
    Query(params): Query<ActivityParams>,
) -> ApiResult<axum::Json<Vec<ActivityEntry>>> {
    let limit = params.limit.unwrap_or(ACTIVITY_DEFAULT);
    if !(1..=ACTIVITY_MAX).contains(&limit) {
        return Err(ApiError::bad_request("limit is 1 to 100."));
    }
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let org = resolve(&mut conn, &id).await?;
    authorize_in(&current, Action::OrganizationRead, org)?;
    let scope = scope(&current, org);
    let rows = db::home::activity(&mut *conn, org, scope, i64::from(limit)).await?;
    Ok(axum::Json(
        rows.into_iter()
            .map(|a| ActivityEntry {
                id: a.id,
                at: a.at,
                action: a.action,
                actor_name: a.actor_name,
                actor_avatar_url: match (a.actor_id, a.actor_avatar_updated_at) {
                    (Some(user), Some(at)) => Some(avatar_url(user, at)),
                    _ => None,
                },
                item: a.item.map(HomeItemView::from),
            })
            .collect(),
    ))
}

/// Notes that the session opened a password or document.
pub(crate) async fn record_view(
    conn: &mut db::PgConnection,
    current: &CurrentSession,
    kind: ViewedKind,
    item: Uuid,
    org: OrganizationId,
) -> ApiResult<()> {
    db::home::record_view(&mut *conn, current.user().id, kind, item, org).await?;
    Ok(())
}
