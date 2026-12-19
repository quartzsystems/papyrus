// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Admin's Activity Logs: everything everyone did, from the audit log.

use axum::extract::State;
use model::{OffsetDateTime, OrganizationId, UserId};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use authz::{Action, Resource};

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::Query,
    session::CurrentSession,
    views::avatar_url,
};

const DEFAULT_PER_PAGE: u32 = 50;
const MAX_PER_PAGE: u32 = 200;

/// Which entries, and which page of them.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LogParams {
    /// Only what this user did.
    pub user_id: Option<Uuid>,
    /// Only what happened in this organization.
    pub organization_id: Option<Uuid>,
    /// Only actions of this kind: the part before the dot, such as `password`.
    pub category: Option<String>,
    /// From 1.
    pub page: Option<u32>,
    /// 1 to 200; 50 by default.
    pub per_page: Option<u32>,
}

/// An organization an entry happened in.
#[derive(Debug, Serialize, ToSchema)]
pub struct LogOrganization {
    pub id: Uuid,
    pub short_id: i64,
    pub name: String,
}

/// One thing someone did.
#[derive(Debug, Serialize, ToSchema)]
pub struct LogEntryView {
    pub id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    /// The action, such as `password.update` or `auth.login`.
    pub action: String,
    #[schema(required = true)]
    pub actor_id: Option<Uuid>,
    /// The actor's name, or their email without one; null for the system or
    /// someone not signed in.
    #[schema(required = true)]
    pub actor_name: Option<String>,
    #[schema(required = true)]
    pub actor_avatar_url: Option<String>,
    #[schema(required = true)]
    pub organization: Option<LogOrganization>,
    /// The kind of thing acted on, such as `password` or `user`.
    pub resource_type: String,
    #[schema(required = true)]
    pub resource_id: Option<Uuid>,
    /// What it is called now, for kinds that have a name and still exist.
    #[schema(required = true)]
    pub resource_name: Option<String>,
    /// Its nine-digit id, for kinds with a page of their own.
    #[schema(required = true)]
    pub resource_short_id: Option<i64>,
    /// Where the request came from.
    #[schema(required = true)]
    pub ip: Option<String>,
    /// More about it, as recorded.
    #[schema(value_type = Object)]
    pub detail: serde_json::Value,
}

/// One page of the activity log.
#[derive(Debug, Serialize, ToSchema)]
pub struct LogPage {
    /// Newest first.
    pub items: Vec<LogEntryView>,
    /// How many entries match.
    pub total: i64,
}

fn per_page(params: &LogParams) -> ApiResult<(i64, i64)> {
    let per_page = params.per_page.unwrap_or(DEFAULT_PER_PAGE);
    if !(1..=MAX_PER_PAGE).contains(&per_page) {
        return Err(ApiError::bad_request("per_page is 1 to 200."));
    }
    let page = params.page.unwrap_or(1);
    if page == 0 {
        return Err(ApiError::bad_request("page starts at 1."));
    }
    Ok((
        i64::from(per_page),
        i64::from(page - 1) * i64::from(per_page),
    ))
}

/// Everything everyone did, newest first: in the organizations you may
/// access, and outside any.
#[utoipa::path(
    get,
    path = "/admin/activity-log",
    tag = "admin",
    operation_id = "activityLog",
    params(LogParams),
    security(("session" = [])),
    responses(
        (status = OK, description = "A page of the log", body = LogPage),
        (status = BAD_REQUEST, description = "Invalid parameters",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    current: CurrentSession,
    Query(params): Query<LogParams>,
) -> ApiResult<axum::Json<LogPage>> {
    current.authorize(Action::ActivityLogRead, Resource::Instance)?;
    let (limit, offset) = per_page(&params)?;
    let within = match &current.access().organizations {
        model::OrganizationAccess::All => None,
        model::OrganizationAccess::Only(orgs) => Some(orgs.iter().copied().collect()),
    };
    let query = db::audit::LogQuery {
        actor: params.user_id.map(UserId::from_uuid),
        organization: params.organization_id.map(OrganizationId::from_uuid),
        category: params.category.filter(|c| !c.is_empty()),
        within,
        limit,
        offset,
    };
    let (entries, total) = db::audit::search(&state.pool, &query).await?;
    Ok(axum::Json(LogPage {
        items: entries
            .into_iter()
            .map(|e| LogEntryView {
                id: e.id.as_uuid(),
                at: e.at,
                action: e.action,
                actor_id: e.actor_id.map(|u| u.as_uuid()),
                actor_avatar_url: match (e.actor_id, e.actor_avatar_updated_at) {
                    (Some(user), Some(at)) => Some(avatar_url(user, at)),
                    _ => None,
                },
                actor_name: e.actor_name,
                organization: e.organization.map(|(id, short_id, name)| LogOrganization {
                    id: id.as_uuid(),
                    short_id,
                    name,
                }),
                resource_type: e.resource_type,
                resource_id: e.resource_id,
                resource_name: e.resource_name,
                resource_short_id: e.resource_short_id,
                ip: e.ip,
                detail: e.detail,
            })
            .collect(),
        total,
    }))
}

/// The kinds of action in the log, for its filter: the parts before the
/// dot, such as `auth` and `password`.
#[utoipa::path(
    get,
    path = "/admin/activity-log/categories",
    tag = "admin",
    operation_id = "activityLogCategories",
    security(("session" = [])),
    responses(
        (status = OK, description = "The kinds of action", body = Vec<String>),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn categories(
    State(state): State<AppState>,
    current: CurrentSession,
) -> ApiResult<axum::Json<Vec<String>>> {
    current.authorize(Action::ActivityLogRead, Resource::Instance)?;
    Ok(axum::Json(db::audit::categories(&state.pool).await?))
}
