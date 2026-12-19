// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Documents of an organization and their folders.
//!
//! A document shows who made it (its owner) and who last changed it, and
//! when. Moving it between folders, archiving and restoring it are not
//! changes to it.
//!
//! A document can be an uploaded PDF or text file, which the page shows. Its
//! contents are sealed on disk with the attachments' (see
//! [`crate::attachment_store`]). Uploading one and reading it each write an
//! audit row, as for attachments.

use axum::{
    body::Body,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use db::PgConnection;
use model::{GroupId, OffsetDateTime, OrganizationId, PasswordAccess, UserId};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use authz::{Action, Resource};

use crate::{
    AppState,
    attachment_store::StoreError,
    error::{ApiError, ApiResult, Problem},
    extract::{Json, Path, Query},
    routes::{
        folders::{self, NewFolder, UpdateFolder},
        organizations::{authorize_in, resolve as resolve_organization},
        passwords::{AccessLevel, audit, missing, present, viewer},
    },
    session::{ClientIp, CurrentSession},
};

/// What a document is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum DocumentKind {
    /// Written text.
    #[default]
    Document,
    /// A canvas to lay things out on.
    Canvas,
    /// An uploaded file shown in the page. Made only by uploading one.
    File,
}

/// What an uploaded file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum DocumentFileType {
    Pdf,
    Text,
}

/// The file a document is.
#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentFileView {
    pub file_type: DocumentFileType,
    /// The name it was uploaded with.
    pub name: String,
    /// Bytes.
    pub size: i64,
    /// Where to read its contents.
    pub url: String,
}

impl DocumentKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Document => "document",
            Self::Canvas => "canvas",
            Self::File => "file",
        }
    }
}

/// A document of an organization.
#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentView {
    pub id: Uuid,
    /// A shorter id for addresses, such as `/documents/123456789`.
    pub short_id: i64,
    pub organization_id: Uuid,
    #[schema(required = true)]
    pub folder_id: Option<Uuid>,
    pub kind: DocumentKind,
    pub name: String,
    /// The file a `file` document is; `null` for the other kinds.
    #[schema(required = true)]
    pub file: Option<DocumentFileView>,
    /// Its status, shown as a dot of its color; `null` without one.
    #[schema(required = true)]
    pub status: Option<DocumentStatusRef>,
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
    /// Who may see it, on top of access to its organization.
    pub access: AccessLevel,
    /// When its text was last published; `null` until it is.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub published_at: Option<OffsetDateTime>,
    /// Whether a draft not yet published is being edited.
    pub has_draft: bool,
}

impl From<db::documents::Document> for DocumentView {
    fn from(d: db::documents::Document) -> Self {
        Self {
            id: d.id,
            short_id: d.short_id,
            organization_id: d.organization_id.as_uuid(),
            folder_id: d.folder_id,
            kind: match d.kind.as_str() {
                "canvas" => DocumentKind::Canvas,
                "file" => DocumentKind::File,
                _ => DocumentKind::Document,
            },
            file: d.file.map(|f| DocumentFileView {
                file_type: if f.file_type == "pdf" {
                    DocumentFileType::Pdf
                } else {
                    DocumentFileType::Text
                },
                name: f.name,
                size: f.size,
                url: format!("/api/v1/documents/{}/file", d.id),
            }),
            name: d.name,
            status: d.status.map(|s| DocumentStatusRef {
                id: s.id,
                name: s.name,
                color: s.color,
            }),
            created_by: d.created_by.map(Uuid::from),
            created_by_name: d.created_by_name,
            created_at: d.created_at,
            updated_at: d.updated_at,
            updated_by: d.updated_by.map(Uuid::from),
            updated_by_name: d.updated_by_name,
            archived_at: d.archived_at,
            access: d.access.into(),
            published_at: d.published_at,
            has_draft: d.has_draft,
        }
    }
}

/// A document's status, as a document shows it.
#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentStatusRef {
    pub id: Uuid,
    pub name: String,
    /// A palette color name, such as `green`.
    pub color: String,
}

/// A folder of documents.
#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentFolderView {
    pub id: Uuid,
    /// A shorter id for addresses, such as `?folder=123456789`.
    pub short_id: i64,
    /// The folder it is in; `null` at the top level.
    #[schema(required = true)]
    pub parent_id: Option<Uuid>,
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
            short_id: f.short_id,
            parent_id: f.parent_id,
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
    /// The statuses a document can be given, by name.
    pub statuses: Vec<DocumentStatusRef>,
}

/// A new document.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateDocument {
    pub name: String,
    /// Absent for written text.
    #[serde(default)]
    pub kind: DocumentKind,
    #[serde(default)]
    pub folder_id: Option<Uuid>,
    /// One of the statuses still offered.
    #[serde(default)]
    pub status_id: Option<Uuid>,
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
    /// Another status, one still offered; `null` clears it. A change to the
    /// document.
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<Uuid>)]
    pub status_id: Option<Option<Uuid>>,
    /// Who may see it. Not a change to the document.
    pub access: Option<AccessLevel>,
    /// With `specific` access: users who may see it.
    pub access_user_ids: Option<Vec<Uuid>>,
    /// With `specific` access: groups whose members may see it.
    pub access_group_ids: Option<Vec<Uuid>>,
}

/// Reads a document id from the path: its id or its short id.
pub(crate) async fn resolve(conn: &mut PgConnection, id: &str) -> ApiResult<Uuid> {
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

/// The document's organization, if the actor may read it and its access lets
/// them see it; otherwise it does not exist for them.
pub(crate) async fn readable(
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
    if !db::documents::visible(&mut *conn, id, viewer(current)).await? {
        return Err(ApiError::not_found("No such document."));
    }
    Ok(org)
}

/// Documents of archived organizations are read-only.
pub(crate) async fn writable(conn: &mut PgConnection, org: OrganizationId) -> ApiResult<()> {
    if db::organizations::get(&mut *conn, org).await?.is_archived() {
        return Err(ApiError::conflict(
            "archived",
            "The organization is archived; its documents cannot be changed.",
        ));
    }
    Ok(())
}

/// A document's folder or status the database refused.
fn item_problem(e: db::Error) -> ApiError {
    match e {
        db::Error::Invalid(what) => ApiError::validation(what.to_owned() + "."),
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
    let documents = db::documents::list(&mut *conn, org, viewer(&current)).await?;
    let statuses = db::document_statuses::list(&mut *conn).await?;
    Ok(axum::Json(DocumentList {
        folders: folders.into_iter().map(DocumentFolderView::from).collect(),
        documents: documents.into_iter().map(DocumentView::from).collect(),
        statuses: statuses
            .into_iter()
            .map(|s| DocumentStatusRef {
                id: s.id,
                name: s.name,
                color: s.color,
            })
            .collect(),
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
    if body.kind == DocumentKind::File {
        return Err(ApiError::validation(
            "A file is added by uploading it.".to_owned(),
        ));
    }
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let org = resolve_organization(&mut tx, &org).await?;
    authorize_in(&current, Action::DocumentCreate, org)?;
    writable(&mut tx, org).await?;
    let document = db::documents::create(
        &mut tx,
        &db::documents::NewDocument {
            organization: org,
            folder: body.folder_id,
            status: body.status_id,
            kind: body.kind.as_str(),
            name: &name,
            created_by: current.user().id,
        },
    )
    .await
    .map_err(item_problem)?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "document.create",
            org,
            "document",
            document.id,
            serde_json::json!({
                "name": document.name,
                "kind": document.kind,
                "folder_id": document.folder_id,
                "status_id": document.status.as_ref().map(|s| s.id),
            }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((
        StatusCode::CREATED,
        axum::Json(DocumentView::from(document)),
    ))
}

/// The file being uploaded as a document, and where it goes.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct UploadDocumentQuery {
    /// The file's name: a `.pdf` or `.txt` file. The document is named after
    /// it, without the extension.
    pub name: String,
    /// The folder to put it in; absent for the top level.
    pub folder_id: Option<Uuid>,
}

fn too_large(max: u64) -> ApiError {
    ApiError::new(
        StatusCode::PAYLOAD_TOO_LARGE,
        "too_large",
        format!("The file is larger than {} MB.", max / (1024 * 1024)),
    )
}

/// Upload a PDF or text file as a document. The body is the file itself, at
/// most 512 MiB for a PDF and 16 MiB for a text file.
#[utoipa::path(
    post,
    path = "/organizations/{id}/documents/upload",
    tag = "documents",
    operation_id = "uploadDocument",
    params(("id" = String, Path, description = "Organization id or short id"), UploadDocumentQuery),
    request_body(description = "The file", content((Vec<u8> = "application/octet-stream"))),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = CREATED, description = "Uploaded", body = DocumentView),
        (status = NOT_FOUND, description = "No such organization",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The organization is archived",
            body = Problem, content_type = "application/problem+json"),
        (status = PAYLOAD_TOO_LARGE, description = "The file is too large",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Not a PDF or text file, or no such folder",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn upload(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(org): Path<String>,
    Query(query): Query<UploadDocumentQuery>,
    headers: HeaderMap,
    body: Body,
) -> ApiResult<impl IntoResponse> {
    let file_name = model::attachment_name(&query.name)?;
    let (file_type, name) = model::document_file(&file_name)?;
    let max = file_type.max_bytes();
    let declared = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    if declared.is_some_and(|n| n > max) {
        return Err(too_large(max));
    }

    // Checked before the upload, and again in the transaction that records it:
    // no connection is held while the file streams in.
    let file_id = Uuid::now_v7();
    let (org, file_key, wrapped) = {
        let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
        let org = resolve_organization(&mut conn, &org).await?;
        authorize_in(&current, Action::DocumentCreate, org)?;
        writable(&mut conn, org).await?;
        let org_key =
            db::passwords::organization_key(&mut conn, &state.organizations_key, org).await?;
        let file_key = vault::DataKey::generate().map_err(ApiError::internal)?;
        let wrapped = org_key
            .wrap(&file_key, &db::documents::file_key_aad(file_id))
            .map_err(ApiError::internal)?;
        (org, file_key, wrapped)
    };

    let size = state
        .attachments
        .write(file_id, &file_key, body, max)
        .await
        .map_err(|e| match e {
            StoreError::TooLarge(_) => too_large(max),
            StoreError::Body(e) => ApiError::bad_request(format!("The upload did not finish: {e}")),
            other => ApiError::internal(other),
        })?;

    let recorded = async {
        let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
        authorize_in(&current, Action::DocumentCreate, org)?;
        writable(&mut tx, org).await?;
        let size = i64::try_from(size).map_err(ApiError::internal)?;
        let document = db::documents::create(
            &mut tx,
            &db::documents::NewDocument {
                organization: org,
                folder: query.folder_id,
                status: None,
                kind: DocumentKind::File.as_str(),
                name: &name,
                created_by: current.user().id,
            },
        )
        .await
        .map_err(item_problem)?;
        db::documents::add_file(
            &mut *tx,
            &db::documents::NewFile {
                id: file_id,
                document: document.id,
                file_type: file_type.as_str(),
                name: &file_name,
                size,
                wrapped_key: &wrapped,
            },
        )
        .await?;
        db::audit::record(
            &mut *tx,
            &audit(
                &current,
                ip,
                "document.create",
                org,
                "document",
                document.id,
                serde_json::json!({
                    "name": document.name,
                    "kind": document.kind,
                    "folder_id": document.folder_id,
                    "file": { "name": file_name, "type": file_type.as_str(), "size": size },
                }),
            ),
        )
        .await?;
        state
            .attachments
            .commit(file_id)
            .await
            .map_err(ApiError::internal)?;
        tx.commit().await.map_err(ApiError::internal)?;
        Ok(document.id)
    }
    .await;
    let id = match recorded {
        Ok(id) => id,
        Err(e) => {
            state.attachments.remove(file_id).await;
            return Err(e);
        }
    };

    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let document = db::documents::get(&mut *conn, id).await?;
    Ok((
        StatusCode::CREATED,
        axum::Json(DocumentView::from(document)),
    ))
}

/// The contents of a document's file, to show in the page. Never shown by the
/// browser itself: it comes as a file to save.
#[utoipa::path(
    get,
    path = "/documents/{id}/file",
    tag = "documents",
    operation_id = "readDocumentFile",
    params(("id" = String, Path, description = "Document id or short id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The file", content_type = "application/octet-stream", body = Vec<u8>),
        (status = NOT_FOUND, description = "No such document, or it is not a file",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn file(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let id = resolve(&mut tx, &id).await?;
    let org = readable(&mut tx, &current, id).await?;
    let document = db::documents::get(&mut *tx, id).await?;
    let Some(file) = document.file else {
        return Err(ApiError::not_found("The document is not a file."));
    };
    let org_key = db::passwords::organization_key(&mut tx, &state.organizations_key, org).await?;
    let wrapped = db::documents::file_key(&mut *tx, file.id).await?;
    let key = org_key
        .unwrap_key(&wrapped, &db::documents::file_key_aad(file.id))
        .map_err(ApiError::internal)?;
    let stream = state.attachments.read(file.id, key).await.map_err(|e| {
        tracing::error!(document = %id, error = %e, "a document's file cannot be read");
        ApiError::not_found("The document's file is missing.")
    })?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "document.file.read",
            org,
            "document",
            id,
            serde_json::json!({ "name": file.name }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream".to_owned()),
            (
                header::CONTENT_DISPOSITION,
                crate::routes::items::disposition(&file.name),
            ),
            (header::CONTENT_LENGTH, file.size.to_string()),
            (header::CACHE_CONTROL, "no-store".to_owned()),
        ],
        Body::from_stream(stream),
    )
        .into_response())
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
    let org = readable(&mut conn, &current, id).await?;
    let document = db::documents::get(&mut *conn, id).await?;
    crate::routes::home::record_view(&mut conn, &current, db::home::ViewedKind::Document, id, org)
        .await?;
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
    let status_before = before.status.as_ref().map(|s| s.id);
    if let Some(status) = body.status_id.filter(|s| *s != status_before) {
        db::documents::set_status(&mut tx, id, status, current.user().id)
            .await
            .map_err(item_problem)?;
        changes.insert(
            "status_id".into(),
            serde_json::json!({ "from": status_before, "to": status }),
        );
    }
    if let Some(folder) = body.folder_id.filter(|f| *f != before.folder_id) {
        db::documents::set_folder(&mut tx, id, org, folder)
            .await
            .map_err(item_problem)?;
        changes.insert(
            "folder_id".into(),
            serde_json::json!({ "from": before.folder_id, "to": folder }),
        );
    }
    if body.access.is_some() || body.access_user_ids.is_some() || body.access_group_ids.is_some() {
        let (old_users, old_groups) = db::documents::access_lists(&mut tx, id).await?;
        let access = body.access.map_or(before.access, PasswordAccess::from);
        let users = body.access_user_ids.as_deref().map_or_else(
            || old_users.clone(),
            |ids| ids.iter().copied().map(UserId::from_uuid).collect(),
        );
        let groups = body.access_group_ids.as_deref().map_or_else(
            || old_groups.clone(),
            |ids| ids.iter().copied().map(GroupId::from_uuid).collect(),
        );
        db::documents::set_access(&mut tx, id, access, &users, &groups).await?;
        let (new_users, new_groups) = db::documents::access_lists(&mut tx, id).await?;
        if access != before.access || new_users != old_users || new_groups != old_groups {
            changes.insert(
                "access".into(),
                serde_json::json!({
                    "from": { "level": before.access.as_str(), "users": old_users, "groups": old_groups },
                    "to": { "level": access.as_str(), "users": new_users, "groups": new_groups },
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

/// Add a folder of documents to an organization, at the top level or inside
/// another folder.
#[utoipa::path(
    post,
    path = "/organizations/{id}/document-folders",
    tag = "documents",
    operation_id = "createDocumentFolder",
    params(("id" = String, Path, description = "Organization id or short id")),
    request_body = NewFolder,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = CREATED, description = "Created", body = DocumentFolderView),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The name is taken there, or the organization is archived",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid name or parent",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create_folder(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(org): Path<String>,
    Json(body): Json<NewFolder>,
) -> ApiResult<impl IntoResponse> {
    let name = model::password_folder_name(&body.name)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let org = resolve_organization(&mut tx, &org).await?;
    crate::routes::organizations::authorize_in(&current, Action::DocumentCreate, org)?;
    writable(&mut tx, org).await?;
    let folder = db::documents::create_folder(&mut tx, org, body.parent_id, &name)
        .await
        .map_err(folders::problem)?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "document_folder.create",
            org,
            "document_folder",
            folder.id,
            serde_json::json!({ "name": folder.name, "parent_id": folder.parent_id }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((
        StatusCode::CREATED,
        axum::Json(DocumentFolderView::from(folder)),
    ))
}

/// Delete a folder of documents. What it holds, folders and documents alike,
/// moves up one level; nothing in it is deleted.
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
        (status = CONFLICT, description = "The organization is archived, or a folder in it would clash with one a level up",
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
    let folder = db::documents::folder(&mut *tx, id)
        .await
        .map_err(|e| missing(e, "No such folder."))?;
    let org = folder.organization_id;
    current
        .authorize(Action::DocumentRead, Resource::Organization(org))
        .map_err(|_| ApiError::not_found("No such folder."))?;
    current.authorize(Action::DocumentArchive, Resource::Organization(org))?;
    writable(&mut tx, org).await?;
    db::documents::delete_folder(&mut tx, id)
        .await
        .map_err(folders::delete_problem)?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "document_folder.delete",
            org,
            "document_folder",
            id,
            serde_json::json!({ "name": folder.name, "parent_id": folder.parent_id }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Rename a folder of documents, or move it into another folder or to the top
/// level.
#[utoipa::path(
    patch,
    path = "/document-folders/{id}",
    tag = "documents",
    operation_id = "updateDocumentFolder",
    params(("id" = Uuid, Path, description = "Folder id")),
    request_body = UpdateFolder,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Changed", body = DocumentFolderView),
        (status = NOT_FOUND, description = "No such folder",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The name is taken there, or the organization is archived",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid name, or a parent inside the folder",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn update_folder(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateFolder>,
) -> ApiResult<axum::Json<DocumentFolderView>> {
    let name = body
        .name
        .as_deref()
        .map(model::password_folder_name)
        .transpose()?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let before = db::documents::folder(&mut *tx, id)
        .await
        .map_err(|e| missing(e, "No such folder."))?;
    let org = before.organization_id;
    current
        .authorize(Action::DocumentRead, Resource::Organization(org))
        .map_err(|_| ApiError::not_found("No such folder."))?;
    current.authorize(Action::DocumentUpdate, Resource::Organization(org))?;
    writable(&mut tx, org).await?;
    let mut changes = serde_json::Map::new();
    if let Some(name) = name.filter(|n| *n != before.name) {
        db::documents::rename_folder(&mut *tx, id, &name)
            .await
            .map_err(folders::problem)?;
        changes.insert(
            "name".into(),
            serde_json::json!({ "from": before.name, "to": name }),
        );
    }
    if let Some(parent) = body.parent_id.filter(|p| *p != before.parent_id) {
        db::documents::move_folder(&mut tx, id, org, parent)
            .await
            .map_err(folders::problem)?;
        changes.insert(
            "parent_id".into(),
            serde_json::json!({ "from": before.parent_id, "to": parent }),
        );
    }
    if !changes.is_empty() {
        db::audit::record(
            &mut *tx,
            &audit(
                &current,
                ip,
                "document_folder.update",
                org,
                "document_folder",
                id,
                serde_json::Value::Object(changes),
            ),
        )
        .await?;
    }
    let after = db::documents::folder(&mut *tx, id).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(DocumentFolderView::from(after)))
}
