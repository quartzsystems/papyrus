// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The document statuses every organization's documents can have, each with
//! the color of its dot: an Admin list.

use axum::{extract::State, http::StatusCode};
use model::{document_status_color, document_status_name};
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

/// A document status still offered, with how many documents (not archived)
/// in any organization have it.
#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentStatusSummary {
    pub id: Uuid,
    pub name: String,
    /// A palette color name, such as `green`.
    pub color: String,
    pub document_count: i64,
}

impl From<db::document_statuses::Status> for DocumentStatusSummary {
    fn from(s: db::document_statuses::Status) -> Self {
        Self {
            id: s.id,
            name: s.name,
            color: s.color,
            document_count: s.document_count,
        }
    }
}

/// A new document status.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewDocumentStatus {
    pub name: String,
    /// One of gray, red, pink, grape, violet, indigo, blue, cyan, teal,
    /// green, lime, yellow or orange.
    pub color: String,
}

/// Changes to a document status. Absent fields stay as they are.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateDocumentStatus {
    pub name: Option<String>,
    pub color: Option<String>,
}

fn problem(e: db::Error) -> ApiError {
    match e {
        db::Error::Conflict(_) => ApiError::conflict("name_taken", "That name is already in use."),
        db::Error::NotFound => ApiError::not_found("No such status."),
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
    let action = format!("document_status.{verb}");
    db::audit::record(
        conn,
        &db::audit::Entry {
            actor_id: Some(current.user().id),
            organization_id: None,
            action: &action,
            resource_type: "document_status",
            resource_id: Some(id),
            ip,
            detail,
        },
    )
    .await?;
    Ok(())
}

/// Every document status still offered, by name, with how many documents
/// have it.
#[utoipa::path(
    get,
    path = "/document-statuses",
    tag = "documents",
    operation_id = "listDocumentStatuses",
    security(("session" = [])),
    responses(
        (status = OK, description = "The statuses", body = Vec<DocumentStatusSummary>),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    current: CurrentSession,
) -> ApiResult<axum::Json<Vec<DocumentStatusSummary>>> {
    current.authorize(Action::DocumentStatusManage, Resource::Instance)?;
    let statuses = db::document_statuses::list(&state.pool).await?;
    Ok(axum::Json(
        statuses
            .into_iter()
            .map(DocumentStatusSummary::from)
            .collect(),
    ))
}

/// Add a document status, for every organization's documents.
#[utoipa::path(
    post,
    path = "/document-statuses",
    tag = "documents",
    operation_id = "createDocumentStatus",
    request_body = NewDocumentStatus,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = CREATED, description = "Created", body = DocumentStatusSummary),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The name is taken",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid name or color",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Json(body): Json<NewDocumentStatus>,
) -> ApiResult<(StatusCode, axum::Json<DocumentStatusSummary>)> {
    current.authorize(Action::DocumentStatusManage, Resource::Instance)?;
    let name = document_status_name(&body.name)?;
    let color = document_status_color(&body.color)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let status = db::document_statuses::create(&mut tx, &name, &color)
        .await
        .map_err(problem)?;
    record(
        &mut tx,
        &current,
        ip,
        "create",
        status.id,
        serde_json::json!({ "name": status.name, "color": status.color }),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((StatusCode::CREATED, axum::Json(status.into())))
}

/// Rename a document status or change its color. Documents that have it
/// show the change.
#[utoipa::path(
    patch,
    path = "/document-statuses/{id}",
    tag = "documents",
    operation_id = "updateDocumentStatus",
    params(("id" = Uuid, Path, description = "Status id")),
    request_body = UpdateDocumentStatus,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Changed", body = DocumentStatusSummary),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such status, or it is archived",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The name is taken",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid name or color",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateDocumentStatus>,
) -> ApiResult<axum::Json<DocumentStatusSummary>> {
    current.authorize(Action::DocumentStatusManage, Resource::Instance)?;
    let name = body.name.as_deref().map(document_status_name).transpose()?;
    let color = body
        .color
        .as_deref()
        .map(document_status_color)
        .transpose()?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let current_status = db::document_statuses::get(&mut *tx, id)
        .await
        .map_err(problem)?;
    let name = name.unwrap_or_else(|| current_status.name.clone());
    let color = color.unwrap_or_else(|| current_status.color.clone());
    let before = db::document_statuses::update(&mut tx, id, &name, &color)
        .await
        .map_err(problem)?;
    let mut changes = serde_json::Map::new();
    if before.name != name {
        changes.insert(
            "name".into(),
            serde_json::json!({ "from": before.name, "to": name }),
        );
    }
    if before.color != color {
        changes.insert(
            "color".into(),
            serde_json::json!({ "from": before.color, "to": color }),
        );
    }
    if !changes.is_empty() {
        record(
            &mut tx,
            &current,
            ip,
            "update",
            id,
            serde_json::Value::Object(changes),
        )
        .await?;
    }
    let status = db::document_statuses::get(&mut *tx, id)
        .await
        .map_err(problem)?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(status.into()))
}

/// Archive a document status. It is no longer offered; documents that have
/// it keep it.
#[utoipa::path(
    post,
    path = "/document-statuses/{id}/archive",
    tag = "documents",
    operation_id = "archiveDocumentStatus",
    params(("id" = Uuid, Path, description = "Status id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "Archived"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such status, or it is already archived",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn archive(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    current.authorize(Action::DocumentStatusManage, Resource::Instance)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let name = db::document_statuses::archive(&mut tx, id)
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
