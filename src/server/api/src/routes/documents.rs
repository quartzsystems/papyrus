// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Documents of an organization and their folders.
//!
//! A document shows who made it (its owner) and who last changed it, and
//! when. Moving it between folders, archiving and restoring it are not
//! changes to it.

use axum::{extract::State, http::StatusCode, response::IntoResponse};
use db::PgConnection;
use model::{OffsetDateTime, OrganizationId};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use authz::{Action, Resource};

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::{Json, Path},
    routes::{
        organizations::{authorize_in, resolve as resolve_organization},
        passwords::{FolderBody, audit, missing, present},
    },
    session::{ClientIp, CurrentSession},
};

/// A document of an organization.
#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentView {
    pub id: Uuid,
    /// A shorter id for addresses, such as `/documents/123456789`.
    pub short_id: i64,
    pub organization_id: Uuid,
    #[schema(required = true)]
    pub folder_id: Option<Uuid>,
    pub name: String,
    /// Who made it: its owner. Absent once that account is gone.
    #[schema(required = true)]
    pub created_by: Option<Uuid>,
    #[schema(required = true)]
    pub created_by_name: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    /// When it was last changed; `null` until it is.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub updated_at: Option<OffsetDateTime>,
    /// Who last changed it; `null` until it is changed, or once that account
    /// is gone.
    #[schema(required = true)]
    pub updated_by: Option<Uuid>,
    #[schema(required = true)]
    pub updated_by_name: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub archived_at: Option<OffsetDateTime>,
}

impl From<db::documents::Document> for DocumentView {
    fn from(d: db::documents::Document) -> Self {
        Self {
            id: d.id,
            short_id: d.short_id,
            organization_id: d.organization_id.as_uuid(),
            folder_id: d.folder_id,
            name: d.name,
            created_by: d.created_by.map(Uuid::from),
            created_by_name: d.created_by_name,
            created_at: d.created_at,
            updated_at: d.updated_at,
            updated_by: d.updated_by.map(Uuid::from),
            updated_by_name: d.updated_by_name,
            archived_at: d.archived_at,
        }
    }
}

/// A folder of documents.
#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentFolderView {
    pub id: Uuid,
    pub name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

impl From<db::documents::Folder> for DocumentFolderView {
    fn from(f: db::documents::Folder) -> Self {
        Self {
            id: f.id,
            name: f.name,
            created_at: f.created_at,
            updated_at: f.updated_at,
        }
    }
}

/// All of an organization's documents and their folders.
#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentList {
    pub folders: Vec<DocumentFolderView>,
    /// Every document, archived ones included, by name.
    pub documents: Vec<DocumentView>,
}

/// A new document.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateDocument {
    pub name: String,
    #[serde(default)]
    pub folder_id: Option<Uuid>,
}

/// Changes to a document. Absent fields stay as they are.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateDocument {
    /// A new name: a change to the document.
    pub name: Option<String>,
    /// Another folder; `null` takes it out of its folder. Not a change to the
    /// document.
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<Uuid>)]
    pub folder_id: Option<Option<Uuid>>,
}

/// Reads a document id from the path: its id or its short id.
async fn resolve(conn: &mut PgConnection, id: &str) -> ApiResult<Uuid> {
    if let Ok(uuid) = id.parse::<Uuid>() {
        return Ok(uuid);
    }
    let short_id = id
        .parse::<i64>()
        .map_err(|_| ApiError::not_found("No such document."))?;
    db::documents::id_for_short_id(conn, short_id)
        .await
        .map_err(|e| missing(e, "No such document."))
}

/// The document's organization, if the actor may read it; otherwise it does
/// not exist for them.
async fn readable(
    conn: &mut PgConnection,
    current: &CurrentSession,
    id: Uuid,
) -> ApiResult<OrganizationId> {
    let org = db::documents::organization_of(&mut *conn, id)
        .await
        .map_err(|e| missing(e, "No such document."))?;
    current
        .authorize(Action::DocumentRead, Resource::Organization(org))
        .map_err(|_| ApiError::not_found("No such document."))?;
    Ok(org)
}

/// The folder's organization, if the actor may read it.
async fn readable_folder(
    conn: &mut PgConnection,
    current: &CurrentSession,
    id: Uuid,
) -> ApiResult<db::documents::Folder> {
    let folder = db::documents::folder(&mut *conn, id)
        .await
        .map_err(|e| missing(e, "No such folder."))?;
    current
        .authorize(
            Action::DocumentRead,
            Resource::Organization(folder.organization_id),
        )
        .map_err(|_| ApiError::not_found("No such folder."))?;
    Ok(folder)
}

/// Documents of archived organizations are read-only.
async fn writable(conn: &mut PgConnection, org: OrganizationId) -> ApiResult<()> {
    if db::organizations::get(&mut *conn, org).await?.is_archived() {
        return Err(ApiError::conflict(
            "archived",
            "The organization is archived; its documents cannot be changed.",
        ));
    }
    Ok(())
}

fn folder_problem(e: db::Error) -> ApiError {
    match e {
        db::Error::Conflict("folder_name_taken") => ApiError::conflict(
            "folder_name_taken",
            "There is already a folder with this name.",
        ),
        db::Error::Invalid(what) => ApiError::validation(format!("folder_id: {what}.")),
        other => other.into(),
    }
}

/// List an organization's documents and folders, archived documents included.
#[utoipa::path(
    get,
    path = "/organizations/{id}/documents",
    tag = "documents",
    operation_id = "listDocuments",
    params(("id" = String, Path, description = "Organization id or short id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The organization's documents", body = DocumentList),
        (status = NOT_FOUND, description = "No such organization",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<String>,
) -> ApiResult<axum::Json<DocumentList>> {
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let org = resolve_organization(&mut conn, &id).await?;
    authorize_in(&current, Action::DocumentRead, org)?;
    let folders = db::documents::folders(&mut *conn, org).await?;
    let documents = db::documents::list(&mut *conn, org).await?;
    Ok(axum::Json(DocumentList {
        folders: folders.into_iter().map(DocumentFolderView::from).collect(),
        documents: documents.into_iter().map(DocumentView::from).collect(),
    }))
}

/// Add a document to an organization.
#[utoipa::path(
    post,
    path = "/organizations/{id}/documents",
    tag = "documents",
    operation_id = "createDocument",
    params(("id" = String, Path, description = "Organization id or short id")),
    request_body = CreateDocument,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = CREATED, description = "Created", body = DocumentView),
        (status = NOT_FOUND, description = "No such organization",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The organization is archived",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid name or folder",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(org): Path<String>,
    Json(body): Json<CreateDocument>,
) -> ApiResult<impl IntoResponse> {
    let name = model::document_name(&body.name)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let org = resolve_organization(&mut tx, &org).await?;
    authorize_in(&current, Action::DocumentCreate, org)?;
    writable(&mut tx, org).await?;
    let document = db::documents::create(
        &mut tx,
        &db::documents::NewDocument {
            organization: org,
            folder: body.folder_id,
            name: &name,
            created_by: current.user().id,
        },
    )
    .await
    .map_err(folder_problem)?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "document.create",
            org,
            "document",
            document.id,
            serde_json::json!({ "name": document.name, "folder_id": document.folder_id }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((
        StatusCode::CREATED,
        axum::Json(DocumentView::from(document)),
    ))
}

/// Get one document, by id or short id.
#[utoipa::path(
    get,
    path = "/documents/{id}",
    tag = "documents",
    operation_id = "getDocument",
    params(("id" = String, Path, description = "Document id or short id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The document", body = DocumentView),
        (status = NOT_FOUND, description = "No such document",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn get(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<String>,
) -> ApiResult<axum::Json<DocumentView>> {
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let id = resolve(&mut conn, &id).await?;
    readable(&mut conn, &current, id).await?;
    let document = db::documents::get(&mut *conn, id).await?;
    Ok(axum::Json(DocumentView::from(document)))
}

/// Rename a document or move it to another folder.
#[utoipa::path(
    patch,
    path = "/documents/{id}",
    tag = "documents",
    operation_id = "updateDocument",
    params(("id" = Uuid, Path, description = "Document id")),
    request_body = UpdateDocument,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Changed", body = DocumentView),
        (status = NOT_FOUND, description = "No such document",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The document or its organization is archived",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid name or folder",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateDocument>,
) -> ApiResult<axum::Json<DocumentView>> {
    let name = body.name.as_deref().map(model::document_name).transpose()?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let org = readable(&mut tx, &current, id).await?;
    current.authorize(Action::DocumentUpdate, Resource::Organization(org))?;
    writable(&mut tx, org).await?;
    db::documents::lock(&mut tx, id).await?;
    let before = db::documents::get(&mut *tx, id).await?;
    if before.is_archived() {
        return Err(ApiError::conflict(
            "archived",
            "Archived documents cannot be changed; restore it first.",
        ));
    }

    let mut changes = serde_json::Map::new();
    if let Some(name) = name.filter(|n| *n != before.name) {
        db::documents::rename(&mut *tx, id, &name, current.user().id).await?;
        changes.insert(
            "name".into(),
            serde_json::json!({ "from": before.name, "to": name }),
        );
    }
    if let Some(folder) = body.folder_id.filter(|f| *f != before.folder_id) {
        db::documents::set_folder(&mut tx, id, org, folder)
            .await
            .map_err(folder_problem)?;
        changes.insert(
            "folder_id".into(),
            serde_json::json!({ "from": before.folder_id, "to": folder }),
        );
    }
    if !changes.is_empty() {
        db::audit::record(
            &mut *tx,
            &audit(
                &current,
                ip,
                "document.update",
                org,
                "document",
                id,
                serde_json::Value::Object(changes),
            ),
        )
        .await?;
    }
    let after = db::documents::get(&mut *tx, id).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(DocumentView::from(after)))
}

async fn set_archived(
    state: &AppState,
    ip: Option<std::net::IpAddr>,
    current: &CurrentSession,
    id: Uuid,
    archived: bool,
) -> ApiResult<axum::Json<DocumentView>> {
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let org = readable(&mut tx, current, id).await?;
    current.authorize(Action::DocumentArchive, Resource::Organization(org))?;
    writable(&mut tx, org).await?;
    db::documents::lock(&mut tx, id).await?;
    let before = db::documents::get(&mut *tx, id).await?;
    if before.is_archived() == archived {
        return Err(if archived {
            ApiError::conflict("already_archived", "The document is already archived.")
        } else {
            ApiError::conflict("not_archived", "The document is not archived.")
        });
    }
    db::documents::set_archived(&mut *tx, id, archived).await?;
    db::audit::record(
        &mut *tx,
        &audit(
            current,
            ip,
            if archived {
                "document.archive"
            } else {
                "document.restore"
            },
            org,
            "document",
            id,
            serde_json::json!({ "name": before.name }),
        ),
    )
    .await?;
    let after = db::documents::get(&mut *tx, id).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(DocumentView::from(after)))
}

/// Archive a document: kept, hidden unless asked for, and read-only.
#[utoipa::path(
    post,
    path = "/documents/{id}/archive",
    tag = "documents",
    operation_id = "archiveDocument",
    params(("id" = Uuid, Path, description = "Document id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Archived", body = DocumentView),
        (status = NOT_FOUND, description = "No such document",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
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
) -> ApiResult<axum::Json<DocumentView>> {
    set_archived(&state, ip, &current, id, true).await
}

/// Restore an archived document.
#[utoipa::path(
    post,
    path = "/documents/{id}/restore",
    tag = "documents",
    operation_id = "restoreDocument",
    params(("id" = Uuid, Path, description = "Document id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Restored", body = DocumentView),
        (status = NOT_FOUND, description = "No such document",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Not archived",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn restore(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<axum::Json<DocumentView>> {
    set_archived(&state, ip, &current, id, false).await
}

/// Add a folder of documents to an organization.
#[utoipa::path(
    post,
    path = "/organizations/{id}/document-folders",
    tag = "documents",
    operation_id = "createDocumentFolder",
    params(("id" = String, Path, description = "Organization id or short id")),
    request_body = FolderBody,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = CREATED, description = "Created", body = DocumentFolderView),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The name is taken, or the organization is archived",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid name",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create_folder(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(org): Path<String>,
    Json(body): Json<FolderBody>,
) -> ApiResult<impl IntoResponse> {
    let name = model::password_folder_name(&body.name)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let org = resolve_organization(&mut tx, &org).await?;
    authorize_in(&current, Action::DocumentCreate, org)?;
    writable(&mut tx, org).await?;
    let folder = db::documents::create_folder(&mut *tx, org, &name)
        .await
        .map_err(folder_problem)?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "document_folder.create",
            org,
            "document_folder",
            folder.id,
            serde_json::json!({ "name": folder.name }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((
        StatusCode::CREATED,
        axum::Json(DocumentFolderView::from(folder)),
    ))
}

/// Delete a folder of documents. Its documents are kept, at the top level.
#[utoipa::path(
    delete,
    path = "/document-folders/{id}",
    tag = "documents",
    operation_id = "deleteDocumentFolder",
    params(("id" = Uuid, Path, description = "Folder id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "Deleted"),
        (status = NOT_FOUND, description = "No such folder",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The organization is archived",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn delete_folder(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let folder = readable_folder(&mut tx, &current, id).await?;
    let org = folder.organization_id;
    current.authorize(Action::DocumentArchive, Resource::Organization(org))?;
    writable(&mut tx, org).await?;
    db::documents::delete_folder(&mut *tx, id).await?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "document_folder.delete",
            org,
            "document_folder",
            id,
            serde_json::json!({ "name": folder.name }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Rename a folder of documents.
#[utoipa::path(
    patch,
    path = "/document-folders/{id}",
    tag = "documents",
    operation_id = "renameDocumentFolder",
    params(("id" = Uuid, Path, description = "Folder id")),
    request_body = FolderBody,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Renamed", body = DocumentFolderView),
        (status = NOT_FOUND, description = "No such folder",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The name is taken, or the organization is archived",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid name",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn rename_folder(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
    Json(body): Json<FolderBody>,
) -> ApiResult<axum::Json<DocumentFolderView>> {
    let name = model::password_folder_name(&body.name)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let before = readable_folder(&mut tx, &current, id).await?;
    let org = before.organization_id;
    current.authorize(Action::DocumentUpdate, Resource::Organization(org))?;
    writable(&mut tx, org).await?;
    if before.name != name {
        db::documents::rename_folder(&mut *tx, id, &name)
            .await
            .map_err(folder_problem)?;
        db::audit::record(
            &mut *tx,
            &audit(
                &current,
                ip,
                "document_folder.rename",
                org,
                "document_folder",
                id,
                serde_json::json!({ "name": { "from": before.name, "to": name } }),
            ),
        )
        .await?;
    }
    let after = db::documents::folder(&mut *tx, id).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(DocumentFolderView::from(after)))
}
