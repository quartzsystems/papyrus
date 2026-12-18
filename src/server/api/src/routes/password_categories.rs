// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The password categories every organization is offered: an Admin list.
//! A password's category stays free text; these are suggestions.

use axum::{extract::State, http::StatusCode};
use model::password_category_name;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use authz::{Action, Resource};

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::{Json, Path},
    session::{ClientIp, CurrentSession},
};

/// A password category still offered, with how many passwords (not archived)
/// in any organization have it.
#[derive(Debug, Serialize, ToSchema)]
pub struct PasswordCategorySummary {
    pub id: Uuid,
    pub name: String,
    pub password_count: i64,
}

impl From<db::password_categories::Category> for PasswordCategorySummary {
    fn from(c: db::password_categories::Category) -> Self {
        Self {
            id: c.id,
            name: c.name,
            password_count: c.password_count,
        }
    }
}

/// The name of a new password category, or a new name for one.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PasswordCategoryName {
    pub name: String,
}

fn problem(e: db::Error) -> ApiError {
    match e {
        db::Error::Conflict(_) => ApiError::conflict("name_taken", "That name is already in use."),
        db::Error::NotFound => ApiError::not_found("No such category."),
        other => other.into(),
    }
}

async fn record(
    conn: &mut db::PgConnection,
    current: &CurrentSession,
    ip: Option<std::net::IpAddr>,
    verb: &str,
    id: Uuid,
    detail: serde_json::Value,
) -> ApiResult<()> {
    let action = format!("password_category.{verb}");
    db::audit::record(
        conn,
        &db::audit::Entry {
            actor_id: Some(current.user().id),
            organization_id: None,
            action: &action,
            resource_type: "password_category",
            resource_id: Some(id),
            ip,
            detail,
        },
    )
    .await?;
    Ok(())
}

/// Every password category still offered, by name, with how many passwords
/// have it.
#[utoipa::path(
    get,
    path = "/password-categories",
    tag = "passwords",
    operation_id = "listPasswordCategories",
    security(("session" = [])),
    responses(
        (status = OK, description = "The categories", body = Vec<PasswordCategorySummary>),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    current: CurrentSession,
) -> ApiResult<axum::Json<Vec<PasswordCategorySummary>>> {
    current.authorize(Action::PasswordCategoryManage, Resource::Instance)?;
    let categories = db::password_categories::list(&state.pool).await?;
    Ok(axum::Json(
        categories
            .into_iter()
            .map(PasswordCategorySummary::from)
            .collect(),
    ))
}

/// Add a password category, for every organization's passwords.
#[utoipa::path(
    post,
    path = "/password-categories",
    tag = "passwords",
    operation_id = "createPasswordCategory",
    request_body = PasswordCategoryName,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = CREATED, description = "Created", body = PasswordCategorySummary),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The name is taken",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid name",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Json(body): Json<PasswordCategoryName>,
) -> ApiResult<(StatusCode, axum::Json<PasswordCategorySummary>)> {
    current.authorize(Action::PasswordCategoryManage, Resource::Instance)?;
    let name = password_category_name(&body.name)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let category = db::password_categories::create(&mut tx, &name)
        .await
        .map_err(problem)?;
    record(
        &mut tx,
        &current,
        ip,
        "create",
        category.id,
        serde_json::json!({ "name": category.name }),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((StatusCode::CREATED, axum::Json(category.into())))
}

/// Rename a password category. Passwords in every organization that have its
/// old name get the new one.
#[utoipa::path(
    patch,
    path = "/password-categories/{id}",
    tag = "passwords",
    operation_id = "renamePasswordCategory",
    params(("id" = Uuid, Path, description = "Category id")),
    request_body = PasswordCategoryName,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Renamed", body = PasswordCategorySummary),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such category, or it is archived",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The name is taken",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid name",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn rename(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
    Json(body): Json<PasswordCategoryName>,
) -> ApiResult<axum::Json<PasswordCategorySummary>> {
    current.authorize(Action::PasswordCategoryManage, Resource::Instance)?;
    let name = password_category_name(&body.name)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let renamed = db::password_categories::rename(&mut tx, id, &name)
        .await
        .map_err(problem)?;
    if renamed.old_name != name || renamed.passwords > 0 {
        record(
            &mut tx,
            &current,
            ip,
            "rename",
            id,
            serde_json::json!({
                "name": { "from": renamed.old_name, "to": name },
                "passwords_renamed": renamed.passwords,
            }),
        )
        .await?;
    }
    let category = db::password_categories::get(&mut *tx, id)
        .await
        .map_err(problem)?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(category.into()))
}

/// Archive a password category. It is no longer suggested; passwords that
/// have it keep it.
#[utoipa::path(
    post,
    path = "/password-categories/{id}/archive",
    tag = "passwords",
    operation_id = "archivePasswordCategory",
    params(("id" = Uuid, Path, description = "Category id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "Archived"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such category, or it is already archived",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn archive(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    current.authorize(Action::PasswordCategoryManage, Resource::Instance)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let name = db::password_categories::archive(&mut tx, id)
        .await
        .map_err(problem)?;
    record(
        &mut tx,
        &current,
        ip,
        "archive",
        id,
        serde_json::json!({ "name": name }),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}
