// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! What every documented item has beside its own fields: attachments and
//! related items. Passwords and documents have routes for them; the checks
//! below take any [`ItemRef`].
//!
//! Attachments are any file up to 512 MiB. Their contents are sealed on disk
//! (see [`crate::attachment_store`]) with a key of their own, wrapped by the
//! organization's data key. Uploading and deleting need the right to change
//! the item; downloading, to read it. Every one writes an audit row.

use axum::{
    body::Body,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use db::{PgConnection, related_items::ItemRef};
use model::{ItemType, OffsetDateTime, OrganizationId};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use authz::{Action, Resource};

use crate::{
    AppState,
    attachment_store::StoreError,
    error::{ApiError, ApiResult, Problem},
    extract::{Json, Path, Query},
    routes::passwords::{audit, readable, resolve, writable},
    session::{ClientIp, CurrentSession},
};

/// A kind of documented item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Password,
    Location,
    Document,
}

impl From<ItemType> for ItemKind {
    fn from(t: ItemType) -> Self {
        match t {
            ItemType::Password => Self::Password,
            ItemType::Location => Self::Location,
            ItemType::Document => Self::Document,
        }
    }
}

impl From<ItemKind> for ItemType {
    fn from(k: ItemKind) -> Self {
        match k {
            ItemKind::Password => Self::Password,
            ItemKind::Location => Self::Location,
            ItemKind::Document => Self::Document,
        }
    }
}

/// The organization of `item`, if the actor may read it; otherwise it does
/// not exist for them.
async fn item_readable(
    conn: &mut PgConnection,
    current: &CurrentSession,
    item: ItemRef,
) -> ApiResult<OrganizationId> {
    match item.kind {
        ItemType::Password => readable(conn, current, item.id).await,
        ItemType::Document => crate::routes::documents::readable(conn, current, item.id).await,
        // A location is the organization's: whoever reads it reads them.
        ItemType::Location => {
            let org = db::items::organization_of(&mut *conn, item)
                .await
                .map_err(|e| crate::routes::passwords::missing(e, "No such item."))?;
            current
                .authorize(Action::OrganizationRead, Resource::Organization(org))
                .map_err(|_| ApiError::not_found("No such item."))?;
            Ok(org)
        }
    }
}

/// Checks the actor may change `org`'s items of `kind`.
fn authorize_change(
    current: &CurrentSession,
    kind: ItemType,
    org: OrganizationId,
) -> ApiResult<()> {
    let action = match kind {
        ItemType::Password => Action::PasswordUpdate,
        ItemType::Location => Action::OrganizationUpdate,
        ItemType::Document => Action::DocumentUpdate,
    };
    current.authorize(action, Resource::Organization(org))
}

/// The organization of `item`, if the actor may change it now: it can be
/// read, the actor may change it, and neither it nor its organization is
/// archived.
async fn item_editable(
    conn: &mut PgConnection,
    current: &CurrentSession,
    item: ItemRef,
) -> ApiResult<OrganizationId> {
    let org = item_readable(&mut *conn, current, item).await?;
    authorize_change(current, item.kind, org)?;
    writable(&mut *conn, org).await?;
    if db::items::get(&mut *conn, item).await?.archived {
        return Err(ApiError::conflict(
            "archived",
            "Archived items cannot be changed; restore it first.",
        ));
    }
    Ok(org)
}

fn item_detail(item: ItemRef) -> serde_json::Value {
    serde_json::json!({ "type": item.kind.as_str(), "id": item.id })
}

// Attachments.

/// A file attached to an item.
#[derive(Debug, Serialize, ToSchema)]
pub struct AttachmentView {
    pub id: Uuid,
    pub name: String,
    /// Bytes.
    pub size: i64,
    /// What the uploading browser said the file was; may be empty.
    pub content_type: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[schema(required = true)]
    pub created_by: Option<Uuid>,
    #[schema(required = true)]
    pub created_by_name: Option<String>,
    /// Where to download it.
    pub download_url: String,
}

impl From<db::attachments::Attachment> for AttachmentView {
    fn from(a: db::attachments::Attachment) -> Self {
        Self {
            download_url: format!("/api/v1/attachments/{}/download", a.id),
            id: a.id,
            name: a.name,
            size: a.size,
            content_type: a.content_type,
            created_at: a.created_at,
            created_by: a.created_by.map(Uuid::from),
            created_by_name: a.created_by_name,
        }
    }
}

/// The name of a file being uploaded.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct UploadQuery {
    /// The file's name; any folders in it are dropped.
    pub name: String,
}

/// A password's attachments, oldest first.
#[utoipa::path(
    get,
    path = "/passwords/{id}/attachments",
    tag = "items",
    operation_id = "listPasswordAttachments",
    params(("id" = String, Path, description = "Password id or short id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The attachments", body = Vec<AttachmentView>),
        (status = NOT_FOUND, description = "No such password",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list_password_attachments(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<String>,
) -> ApiResult<axum::Json<Vec<AttachmentView>>> {
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let item = ItemRef::password(resolve(&mut conn, &id).await?);
    list_attachments(&mut conn, &current, item).await
}

/// A document's attachments, oldest first.
#[utoipa::path(
    get,
    path = "/documents/{id}/attachments",
    tag = "items",
    operation_id = "listDocumentAttachments",
    params(("id" = String, Path, description = "Document id or short id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The attachments", body = Vec<AttachmentView>),
        (status = NOT_FOUND, description = "No such document",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list_document_attachments(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<String>,
) -> ApiResult<axum::Json<Vec<AttachmentView>>> {
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let item = ItemRef::document(crate::routes::documents::resolve(&mut conn, &id).await?);
    list_attachments(&mut conn, &current, item).await
}

async fn list_attachments(
    conn: &mut PgConnection,
    current: &CurrentSession,
    item: ItemRef,
) -> ApiResult<axum::Json<Vec<AttachmentView>>> {
    item_readable(&mut *conn, current, item).await?;
    let list = db::attachments::of(&mut *conn, item).await?;
    Ok(axum::Json(
        list.into_iter().map(AttachmentView::from).collect(),
    ))
}

fn too_large() -> ApiError {
    ApiError::new(
        StatusCode::PAYLOAD_TOO_LARGE,
        "too_large",
        format!(
            "The file is larger than {} MB.",
            model::MAX_ATTACHMENT_BYTES / (1024 * 1024)
        ),
    )
}

/// Attach a file to a password. The body is the file itself, any type, at
/// most 512 MiB; its name is the `name` parameter.
#[utoipa::path(
    post,
    path = "/passwords/{id}/attachments",
    tag = "items",
    operation_id = "attachToPassword",
    params(("id" = Uuid, Path, description = "Password id"), UploadQuery),
    request_body(description = "The file", content((Vec<u8> = "application/octet-stream"))),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = CREATED, description = "Attached", body = AttachmentView),
        (status = NOT_FOUND, description = "No such password",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The password or its organization is archived",
            body = Problem, content_type = "application/problem+json"),
        (status = PAYLOAD_TOO_LARGE, description = "The file is larger than 512 MiB",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "No usable file name",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn attach_to_password(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
    Query(query): Query<UploadQuery>,
    headers: HeaderMap,
    body: Body,
) -> ApiResult<impl IntoResponse> {
    attach(
        &state,
        ip,
        &current,
        ItemRef::password(id),
        &query,
        &headers,
        body,
    )
    .await
}

/// Attach a file to a document. The body is the file itself, any type, at
/// most 512 MiB; its name is the `name` parameter.
#[utoipa::path(
    post,
    path = "/documents/{id}/attachments",
    tag = "items",
    operation_id = "attachToDocument",
    params(("id" = Uuid, Path, description = "Document id"), UploadQuery),
    request_body(description = "The file", content((Vec<u8> = "application/octet-stream"))),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = CREATED, description = "Attached", body = AttachmentView),
        (status = NOT_FOUND, description = "No such document",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The document or its organization is archived",
            body = Problem, content_type = "application/problem+json"),
        (status = PAYLOAD_TOO_LARGE, description = "The file is larger than 512 MiB",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "No usable file name",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn attach_to_document(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
    Query(query): Query<UploadQuery>,
    headers: HeaderMap,
    body: Body,
) -> ApiResult<impl IntoResponse> {
    attach(
        &state,
        ip,
        &current,
        ItemRef::document(id),
        &query,
        &headers,
        body,
    )
    .await
}

async fn attach(
    state: &AppState,
    ip: Option<std::net::IpAddr>,
    current: &CurrentSession,
    item: ItemRef,
    query: &UploadQuery,
    headers: &HeaderMap,
    body: Body,
) -> ApiResult<(StatusCode, axum::Json<AttachmentView>)> {
    let current = current.clone();
    let name = model::attachment_name(&query.name)?;
    let declared = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    if declared.is_some_and(|n| n > model::MAX_ATTACHMENT_BYTES) {
        return Err(too_large());
    }
    let content_type: String = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .take(255)
        .collect();

    // Checked before the upload, and again in the transaction that records it:
    // no connection is held while the file streams in.
    let attachment_id = Uuid::now_v7();
    let (org, file_key, wrapped) = {
        let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
        let org = item_editable(&mut conn, &current, item).await?;
        let org_key =
            db::passwords::organization_key(&mut conn, &state.organizations_key, org).await?;
        let file_key = vault::DataKey::generate().map_err(ApiError::internal)?;
        let wrapped = org_key
            .wrap(&file_key, &db::attachments::key_aad(attachment_id))
            .map_err(ApiError::internal)?;
        (org, file_key, wrapped)
    };

    let size = state
        .attachments
        .write(attachment_id, &file_key, body, model::MAX_ATTACHMENT_BYTES)
        .await
        .map_err(|e| match e {
            StoreError::TooLarge(_) => too_large(),
            StoreError::Body(e) => ApiError::bad_request(format!("The upload did not finish: {e}")),
            other => ApiError::internal(other),
        })?;

    let recorded = async {
        let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
        let org_now = item_editable(&mut tx, &current, item).await?;
        if org_now != org {
            return Err(ApiError::not_found("No such item."));
        }
        let size = i64::try_from(size).map_err(ApiError::internal)?;
        db::attachments::create(
            &mut *tx,
            &db::attachments::NewAttachment {
                id: attachment_id,
                organization: org,
                item,
                name: &name,
                size,
                content_type: &content_type,
                wrapped_key: &wrapped,
                created_by: current.user().id,
            },
        )
        .await?;
        db::audit::record(
            &mut *tx,
            &audit(
                &current,
                ip,
                "attachment.create",
                org,
                "attachment",
                attachment_id,
                serde_json::json!({ "item": item_detail(item), "name": name, "size": size }),
            ),
        )
        .await?;
        state
            .attachments
            .commit(attachment_id)
            .await
            .map_err(ApiError::internal)?;
        tx.commit().await.map_err(ApiError::internal)?;
        Ok(())
    }
    .await;
    if let Err(e) = recorded {
        state.attachments.remove(attachment_id).await;
        return Err(e);
    }

    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let view = AttachmentView::from(db::attachments::get(&mut *conn, attachment_id).await?);
    Ok((StatusCode::CREATED, axum::Json(view)))
}

/// The attachment, if the actor may read its item.
async fn attachment(
    conn: &mut PgConnection,
    current: &CurrentSession,
    id: Uuid,
) -> ApiResult<db::attachments::Attachment> {
    let a = db::attachments::get(&mut *conn, id)
        .await
        .map_err(|e| crate::routes::passwords::missing(e, "No such attachment."))?;
    item_readable(conn, current, a.item)
        .await
        .map_err(|e| match e.status() {
            StatusCode::NOT_FOUND => ApiError::not_found("No such attachment."),
            _ => e,
        })?;
    Ok(a)
}

/// `Content-Disposition` for downloading a file called `name`: an ASCII name
/// for old clients and the exact one, percent-encoded, for the rest.
pub(crate) fn disposition(name: &str) -> String {
    let ascii: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() && c != '"' && c != '\\' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let mut encoded = String::new();
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || b"!#$&+-.^_`|~".contains(&b) {
            encoded.push(char::from(b));
        } else {
            encoded.push_str(&format!("%{b:02X}"));
        }
    }
    format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{encoded}")
}

/// Download an attachment. Always as a file to save, never shown in the page.
#[utoipa::path(
    get,
    path = "/attachments/{id}/download",
    tag = "items",
    operation_id = "downloadAttachment",
    params(("id" = Uuid, Path, description = "Attachment id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The file", content_type = "application/octet-stream", body = Vec<u8>),
        (status = NOT_FOUND, description = "No such attachment",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn download(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<Response> {
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let a = attachment(&mut tx, &current, id).await?;
    let org_key =
        db::passwords::organization_key(&mut tx, &state.organizations_key, a.organization_id)
            .await?;
    let wrapped = db::attachments::wrapped_key(&mut *tx, id).await?;
    let key = org_key
        .unwrap_key(&wrapped, &db::attachments::key_aad(id))
        .map_err(ApiError::internal)?;
    let stream = state.attachments.read(id, key).await.map_err(|e| {
        tracing::error!(attachment = %id, error = %e, "an attachment's file cannot be read");
        ApiError::not_found("The attachment's file is missing.")
    })?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "attachment.download",
            a.organization_id,
            "attachment",
            id,
            serde_json::json!({ "item": item_detail(a.item), "name": a.name }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream".to_owned()),
            (header::CONTENT_DISPOSITION, disposition(&a.name)),
            (header::CONTENT_LENGTH, a.size.to_string()),
            (header::CACHE_CONTROL, "no-store".to_owned()),
        ],
        Body::from_stream(stream),
    )
        .into_response())
}

/// Delete an attachment, and its file.
#[utoipa::path(
    delete,
    path = "/attachments/{id}",
    tag = "items",
    operation_id = "deleteAttachment",
    params(("id" = Uuid, Path, description = "Attachment id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "Deleted"),
        (status = NOT_FOUND, description = "No such attachment",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The item or its organization is archived",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn delete_attachment(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let a = attachment(&mut tx, &current, id).await?;
    let org = item_editable(&mut tx, &current, a.item).await?;
    db::attachments::delete(&mut *tx, id).await?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "attachment.delete",
            org,
            "attachment",
            id,
            serde_json::json!({ "item": item_detail(a.item), "name": a.name, "size": a.size }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    state.attachments.remove(id).await;
    Ok(StatusCode::NO_CONTENT)
}

// Related items.

/// A documented item of an organization.
#[derive(Debug, Serialize, ToSchema)]
pub struct ItemView {
    pub item_type: ItemKind,
    pub item_id: Uuid,
    /// The item's nine-digit id, for its address; absent for items without a
    /// page of their own, such as locations.
    #[schema(required = true)]
    pub short_id: Option<i64>,
    pub name: String,
    /// A word about it, such as a password's category or a location's city;
    /// may be empty.
    pub detail: String,
    pub archived: bool,
}

impl From<db::items::ItemSummary> for ItemView {
    fn from(i: db::items::ItemSummary) -> Self {
        Self {
            item_type: i.item.kind.into(),
            item_id: i.item.id,
            short_id: i.short_id,
            name: i.name,
            detail: i.detail,
            archived: i.archived,
        }
    }
}

/// An item related to the one asked about.
#[derive(Debug, Serialize, ToSchema)]
pub struct RelatedItemView {
    /// The link's id, to remove it.
    pub id: Uuid,
    pub item_type: ItemKind,
    pub item_id: Uuid,
    /// The item's nine-digit id, for its address; absent for items without a
    /// page of their own, such as locations.
    #[schema(required = true)]
    pub short_id: Option<i64>,
    pub name: String,
    /// A word about it, such as a password's category or a location's city;
    /// may be empty.
    pub detail: String,
    pub archived: bool,
}

/// An item to relate to.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AddRelatedItem {
    pub item_type: ItemKind,
    pub item_id: Uuid,
}

/// What `viewer` may see of the item at the other end of `link`, or `None`.
async fn related_view(
    conn: &mut PgConnection,
    viewer: db::passwords::Viewer,
    link: &db::related_items::Link,
    of: ItemRef,
) -> ApiResult<Option<RelatedItemView>> {
    let other = link.other(of);
    let hidden = match other.kind {
        ItemType::Password => !db::passwords::visible(&mut *conn, other.id, viewer).await?,
        ItemType::Document => !db::documents::visible(&mut *conn, other.id, viewer).await?,
        ItemType::Location => false,
    };
    if hidden {
        return Ok(None);
    }
    let i = match db::items::get(&mut *conn, other).await {
        Ok(i) => i,
        Err(db::Error::NotFound) => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    Ok(Some(RelatedItemView {
        id: link.id,
        item_type: other.kind.into(),
        item_id: other.id,
        short_id: i.short_id,
        name: i.name,
        detail: i.detail,
        archived: i.archived,
    }))
}

/// Every item of an organization the user may see, archived ones included:
/// passwords, then locations, then documents, each by name. What related items
/// are picked from.
#[utoipa::path(
    get,
    path = "/organizations/{id}/items",
    tag = "items",
    operation_id = "listOrganizationItems",
    params(("id" = String, Path, description = "Organization id or short id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The items", body = Vec<ItemView>),
        (status = NOT_FOUND, description = "No such organization",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list_organization_items(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<String>,
) -> ApiResult<axum::Json<Vec<ItemView>>> {
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let org = crate::routes::organizations::resolve(&mut conn, &id).await?;
    crate::routes::organizations::authorize_in(&current, Action::OrganizationRead, org)?;
    let viewer = crate::routes::passwords::viewer(&current);
    let mut items = db::items::in_organization(&mut *conn, org, viewer).await?;
    // Passwords need the right to read them on top of the organization.
    if current
        .authorize(Action::PasswordRead, Resource::Organization(org))
        .is_err()
    {
        items.retain(|i| i.item.kind != ItemType::Password);
    }
    if current
        .authorize(Action::DocumentRead, Resource::Organization(org))
        .is_err()
    {
        items.retain(|i| i.item.kind != ItemType::Document);
    }
    Ok(axum::Json(items.into_iter().map(ItemView::from).collect()))
}

/// A password's related items that the user may see, oldest link first.
#[utoipa::path(
    get,
    path = "/passwords/{id}/related-items",
    tag = "items",
    operation_id = "listPasswordRelatedItems",
    params(("id" = String, Path, description = "Password id or short id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The related items", body = Vec<RelatedItemView>),
        (status = NOT_FOUND, description = "No such password",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list_password_related(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<String>,
) -> ApiResult<axum::Json<Vec<RelatedItemView>>> {
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let item = ItemRef::password(resolve(&mut conn, &id).await?);
    list_related(&mut conn, &current, item).await
}

/// A document's related items that the user may see, oldest link first.
#[utoipa::path(
    get,
    path = "/documents/{id}/related-items",
    tag = "items",
    operation_id = "listDocumentRelatedItems",
    params(("id" = String, Path, description = "Document id or short id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The related items", body = Vec<RelatedItemView>),
        (status = NOT_FOUND, description = "No such document",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list_document_related(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<String>,
) -> ApiResult<axum::Json<Vec<RelatedItemView>>> {
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let item = ItemRef::document(crate::routes::documents::resolve(&mut conn, &id).await?);
    list_related(&mut conn, &current, item).await
}

async fn list_related(
    conn: &mut PgConnection,
    current: &CurrentSession,
    item: ItemRef,
) -> ApiResult<axum::Json<Vec<RelatedItemView>>> {
    item_readable(&mut *conn, current, item).await?;
    let viewer = crate::routes::passwords::viewer(current);
    let mut out = Vec::new();
    for link in db::related_items::of(&mut *conn, item).await? {
        if let Some(view) = related_view(&mut *conn, viewer, &link, item).await? {
            out.push(view);
        }
    }
    Ok(axum::Json(out))
}

/// Relate another item of the same organization to a password. The link shows
/// on both.
#[utoipa::path(
    post,
    path = "/passwords/{id}/related-items",
    tag = "items",
    operation_id = "addPasswordRelatedItem",
    params(("id" = Uuid, Path, description = "Password id")),
    request_body = AddRelatedItem,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = CREATED, description = "Related", body = RelatedItemView),
        (status = NOT_FOUND, description = "No such password or item",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Already related, or archived",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "The item is this password itself",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn add_password_related(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
    Json(body): Json<AddRelatedItem>,
) -> ApiResult<impl IntoResponse> {
    add_related(&state, ip, &current, ItemRef::password(id), &body).await
}

/// Relate another item of the same organization to a document. The link shows
/// on both.
#[utoipa::path(
    post,
    path = "/documents/{id}/related-items",
    tag = "items",
    operation_id = "addDocumentRelatedItem",
    params(("id" = Uuid, Path, description = "Document id")),
    request_body = AddRelatedItem,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = CREATED, description = "Related", body = RelatedItemView),
        (status = NOT_FOUND, description = "No such document or item",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Already related, or archived",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "The item is this document itself",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn add_document_related(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
    Json(body): Json<AddRelatedItem>,
) -> ApiResult<impl IntoResponse> {
    add_related(&state, ip, &current, ItemRef::document(id), &body).await
}

async fn add_related(
    state: &AppState,
    ip: Option<std::net::IpAddr>,
    current: &CurrentSession,
    source: ItemRef,
    body: &AddRelatedItem,
) -> ApiResult<(StatusCode, axum::Json<RelatedItemView>)> {
    let current = current.clone();
    let target = ItemRef {
        kind: body.item_type.into(),
        id: body.item_id,
    };
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let org = item_editable(&mut tx, &current, source).await?;
    let target_org = item_readable(&mut tx, &current, target)
        .await
        .map_err(|e| match e.status() {
            StatusCode::NOT_FOUND => ApiError::not_found("No such item."),
            _ => e,
        })?;
    if target_org != org {
        return Err(ApiError::not_found("No such item in this organization."));
    }
    let link = db::related_items::add(&mut *tx, org, source, target, current.user().id)
        .await
        .map_err(|e| match e {
            db::Error::Conflict(code) => {
                ApiError::conflict(code, "These items are related already.")
            }
            db::Error::Invalid(what) => ApiError::validation(format!("item_id: {what}.")),
            other => other.into(),
        })?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "related_item.add",
            org,
            "related_item",
            link.id,
            serde_json::json!({ "source": item_detail(source), "target": item_detail(target) }),
        ),
    )
    .await?;
    let view = related_view(
        &mut tx,
        crate::routes::passwords::viewer(&current),
        &link,
        source,
    )
    .await?
    .ok_or_else(|| ApiError::not_found("No such item."))?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((StatusCode::CREATED, axum::Json(view)))
}

/// Remove a link between two items. Both stay; it shows on neither.
#[utoipa::path(
    delete,
    path = "/related-items/{id}",
    tag = "items",
    operation_id = "removeRelatedItem",
    params(("id" = Uuid, Path, description = "The link's id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "Removed"),
        (status = NOT_FOUND, description = "No such link",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The item or its organization is archived",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn remove_related(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let link = db::related_items::get(&mut *tx, id)
        .await
        .map_err(|e| crate::routes::passwords::missing(e, "No such link."))?;
    // Both ends must be ones one can see, in an organization where one may
    // change them. Either may be archived: a link can be removed from the
    // side that is not.
    let not_found = |e: ApiError| match e.status() {
        StatusCode::NOT_FOUND => ApiError::not_found("No such link."),
        _ => e,
    };
    item_readable(&mut tx, &current, link.target)
        .await
        .map_err(not_found)?;
    let org = item_readable(&mut tx, &current, link.source)
        .await
        .map_err(not_found)?;
    authorize_change(&current, link.source.kind, org)?;
    writable(&mut tx, org).await?;
    db::related_items::delete(&mut *tx, id).await?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "related_item.remove",
            org,
            "related_item",
            id,
            serde_json::json!({
                "source": item_detail(link.source),
                "target": item_detail(link.target),
            }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}
