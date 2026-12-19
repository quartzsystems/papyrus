// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! What a written document says, and what it shows beside its text.
//!
//! The text is Markdown, with HTML where Markdown has none; the HTML is
//! cleaned on save (see [`model::document_content`]). Editing keeps one
//! draft, saved as one types, which only those who may change the document
//! see. Publishing makes the draft what readers see and keeps it as a
//! numbered revision; restoring a revision puts it back into the draft.
//!
//! A document can show passwords of its organization. Readers see those they
//! may see and reveal them as on the password's own page, where each reveal
//! is audited.

use axum::{extract::State, http::StatusCode, response::IntoResponse};
use model::OffsetDateTime;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use authz::{Action, Resource};

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::{Json, Path},
    routes::{
        documents::{readable, resolve, writable},
        passwords::{AccessLevel, audit, missing, viewer},
    },
    session::{ClientIp, CurrentSession},
};

/// A document's text.
#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentContentView {
    /// The published text, in Markdown with cleaned HTML; empty until
    /// something is published.
    pub content: String,
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub published_at: Option<OffsetDateTime>,
    #[schema(required = true)]
    pub published_by_name: Option<String>,
    /// The number of the last revision; `null` until the first publish.
    #[schema(required = true)]
    pub version: Option<i32>,
    /// The draft being edited; `null` without one, and for those who may not
    /// change the document.
    #[schema(required = true)]
    pub draft: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub draft_saved_at: Option<OffsetDateTime>,
    #[schema(required = true)]
    pub draft_saved_by_name: Option<String>,
    /// Whether the reader may edit it: change it, in an organization not
    /// archived, while it is not archived itself.
    pub editable: bool,
}

/// Text to keep as the draft.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DocumentDraft {
    /// Markdown, with HTML where needed; at most 1,000,000 characters.
    pub content: String,
}

/// A published version of a document.
#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentRevisionView {
    pub version: i32,
    /// The document's name when it was published.
    pub name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[schema(required = true)]
    pub created_by_name: Option<String>,
}

/// A published version of a document, with its text.
#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentRevisionContent {
    pub version: i32,
    pub name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[schema(required = true)]
    pub created_by_name: Option<String>,
    pub content: String,
}

/// Who may see a document.
#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentAccessView {
    pub access: AccessLevel,
    /// With `specific` access: the users who may see it.
    pub access_user_ids: Vec<Uuid>,
    /// With `specific` access: the groups whose members may see it.
    pub access_group_ids: Vec<Uuid>,
}

/// A password a document shows.
#[derive(Debug, Serialize, ToSchema)]
pub struct EmbeddedPasswordView {
    pub id: Uuid,
    pub short_id: i64,
    pub name: String,
    pub username: String,
    pub url: String,
    pub category: String,
    /// Whether it has a value to reveal.
    pub has_password: bool,
    /// Whether it has a one-time code.
    pub has_otp: bool,
    pub archived: bool,
}

/// A password to show in a document.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EmbedPassword {
    pub password_id: Uuid,
}

/// Whether the actor may change the document now.
async fn may_edit(
    conn: &mut db::PgConnection,
    current: &CurrentSession,
    org: model::OrganizationId,
    document: &db::documents::Document,
) -> ApiResult<bool> {
    Ok(current
        .authorize(Action::DocumentUpdate, Resource::Organization(org))
        .is_ok()
        && !document.is_archived()
        && !db::organizations::get(&mut *conn, org).await?.is_archived())
}

/// The organization of a written document the actor may change now; the
/// caller's transaction holds it locked.
async fn editable(
    conn: &mut db::PgConnection,
    current: &CurrentSession,
    id: Uuid,
) -> ApiResult<(model::OrganizationId, db::documents::Document)> {
    let org = readable(&mut *conn, current, id).await?;
    current.authorize(Action::DocumentUpdate, Resource::Organization(org))?;
    writable(&mut *conn, org).await?;
    db::documents::lock(&mut *conn, id).await?;
    let document = db::documents::get(&mut *conn, id).await?;
    if document.is_archived() {
        return Err(ApiError::conflict(
            "archived",
            "Archived documents cannot be changed; restore it first.",
        ));
    }
    Ok((org, document))
}

fn written(document: &db::documents::Document) -> ApiResult<()> {
    if document.kind != "document" {
        return Err(ApiError::conflict(
            "not_text",
            "Only written documents have text.",
        ));
    }
    Ok(())
}

async fn content_view(
    conn: &mut db::PgConnection,
    current: &CurrentSession,
    org: model::OrganizationId,
    document: &db::documents::Document,
) -> ApiResult<DocumentContentView> {
    let c = db::documents::content(&mut *conn, document.id).await?;
    let editable = may_edit(conn, current, org, document).await?;
    Ok(DocumentContentView {
        content: c.content,
        published_at: c.published_at,
        published_by_name: c.published_by_name,
        version: c.version,
        draft: if editable { c.draft } else { None },
        draft_saved_at: if editable { c.draft_saved_at } else { None },
        draft_saved_by_name: if editable {
            c.draft_saved_by_name
        } else {
            None
        },
        editable,
    })
}

/// A document's text, and its draft for those who may change it.
#[utoipa::path(
    get,
    path = "/documents/{id}/content",
    tag = "documents",
    operation_id = "getDocumentContent",
    params(("id" = String, Path, description = "Document id or short id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The text", body = DocumentContentView),
        (status = NOT_FOUND, description = "No such document",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn get(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<String>,
) -> ApiResult<axum::Json<DocumentContentView>> {
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let id = resolve(&mut conn, &id).await?;
    let org = readable(&mut conn, &current, id).await?;
    let document = db::documents::get(&mut *conn, id).await?;
    Ok(axum::Json(
        content_view(&mut conn, &current, org, &document).await?,
    ))
}

/// Keep the draft of a written document. Readers do not see it until it is
/// published. The same text again changes nothing.
#[utoipa::path(
    put,
    path = "/documents/{id}/draft",
    tag = "documents",
    operation_id = "saveDocumentDraft",
    params(("id" = Uuid, Path, description = "Document id")),
    request_body = DocumentDraft,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Saved", body = DocumentContentView),
        (status = NOT_FOUND, description = "No such document",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Archived, or not a written document",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Too long",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn save_draft(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
    Json(body): Json<DocumentDraft>,
) -> ApiResult<axum::Json<DocumentContentView>> {
    let text = model::document_content(&body.content)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let (org, document) = editable(&mut tx, &current, id).await?;
    written(&document)?;
    let before = db::documents::content(&mut *tx, id).await?;
    if before.draft.as_deref() != Some(text.as_str()) {
        db::documents::save_draft(&mut *tx, id, &text, current.user().id).await?;
        db::audit::record(
            &mut *tx,
            &audit(
                &current,
                ip,
                "document.draft_save",
                org,
                "document",
                id,
                serde_json::json!({ "name": document.name, "length": text.chars().count() }),
            ),
        )
        .await?;
    }
    let view = content_view(&mut tx, &current, org, &document).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(view))
}

/// Throw a document's draft away; the published text stays.
#[utoipa::path(
    delete,
    path = "/documents/{id}/draft",
    tag = "documents",
    operation_id = "discardDocumentDraft",
    params(("id" = Uuid, Path, description = "Document id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Discarded", body = DocumentContentView),
        (status = NOT_FOUND, description = "No such document",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Archived, or there is no draft",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn discard_draft(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<axum::Json<DocumentContentView>> {
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let (org, document) = editable(&mut tx, &current, id).await?;
    if !document.has_draft {
        return Err(ApiError::conflict("no_draft", "There is no draft."));
    }
    db::documents::discard_draft(&mut *tx, id).await?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "document.draft_discard",
            org,
            "document",
            id,
            serde_json::json!({ "name": document.name }),
        ),
    )
    .await?;
    let document = db::documents::get(&mut *tx, id).await?;
    let view = content_view(&mut tx, &current, org, &document).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(view))
}

/// Publish a written document's draft: readers see it from now on, and it is
/// kept as a new revision. Without a draft, only a document never published
/// can be published (as it is).
#[utoipa::path(
    post,
    path = "/documents/{id}/publish",
    tag = "documents",
    operation_id = "publishDocument",
    params(("id" = Uuid, Path, description = "Document id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Published", body = DocumentContentView),
        (status = NOT_FOUND, description = "No such document",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Archived, not a written document, or nothing to publish",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn publish(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<axum::Json<DocumentContentView>> {
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let (org, document) = editable(&mut tx, &current, id).await?;
    written(&document)?;
    if !document.has_draft && document.published_at.is_some() {
        return Err(ApiError::conflict(
            "nothing_to_publish",
            "There are no changes to publish.",
        ));
    }
    let version = db::documents::publish(&mut tx, id, current.user().id).await?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "document.publish",
            org,
            "document",
            id,
            serde_json::json!({ "name": document.name, "version": version }),
        ),
    )
    .await?;
    let document = db::documents::get(&mut *tx, id).await?;
    let view = content_view(&mut tx, &current, org, &document).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(view))
}

/// A document's revisions, newest first.
#[utoipa::path(
    get,
    path = "/documents/{id}/revisions",
    tag = "documents",
    operation_id = "listDocumentRevisions",
    params(("id" = String, Path, description = "Document id or short id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The revisions", body = Vec<DocumentRevisionView>),
        (status = NOT_FOUND, description = "No such document",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn revisions(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<String>,
) -> ApiResult<axum::Json<Vec<DocumentRevisionView>>> {
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let id = resolve(&mut conn, &id).await?;
    readable(&mut conn, &current, id).await?;
    let list = db::documents::revisions(&mut *conn, id).await?;
    Ok(axum::Json(
        list.into_iter()
            .map(|r| DocumentRevisionView {
                version: r.version,
                name: r.name,
                created_at: r.created_at,
                created_by_name: r.created_by_name,
            })
            .collect(),
    ))
}

/// One revision of a document, with its text.
#[utoipa::path(
    get,
    path = "/documents/{id}/revisions/{version}",
    tag = "documents",
    operation_id = "getDocumentRevision",
    params(
        ("id" = String, Path, description = "Document id or short id"),
        ("version" = i32, Path, description = "Revision number"),
    ),
    security(("session" = [])),
    responses(
        (status = OK, description = "The revision", body = DocumentRevisionContent),
        (status = NOT_FOUND, description = "No such document or revision",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn revision(
    State(state): State<AppState>,
    current: CurrentSession,
    Path((id, version)): Path<(String, i32)>,
) -> ApiResult<axum::Json<DocumentRevisionContent>> {
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let id = resolve(&mut conn, &id).await?;
    readable(&mut conn, &current, id).await?;
    let r = db::documents::revision(&mut *conn, id, version)
        .await
        .map_err(|e| missing(e, "No such revision."))?;
    Ok(axum::Json(DocumentRevisionContent {
        version: r.version,
        name: r.name,
        created_at: r.created_at,
        created_by_name: r.created_by_name,
        content: r.content,
    }))
}

/// Put a revision's text into the draft, to publish again.
#[utoipa::path(
    post,
    path = "/documents/{id}/revisions/{version}/restore",
    tag = "documents",
    operation_id = "restoreDocumentRevision",
    params(
        ("id" = Uuid, Path, description = "Document id"),
        ("version" = i32, Path, description = "Revision number"),
    ),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "In the draft", body = DocumentContentView),
        (status = NOT_FOUND, description = "No such document or revision",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Archived",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn restore_revision(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path((id, version)): Path<(Uuid, i32)>,
) -> ApiResult<axum::Json<DocumentContentView>> {
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let (org, document) = editable(&mut tx, &current, id).await?;
    written(&document)?;
    let r = db::documents::revision(&mut *tx, id, version)
        .await
        .map_err(|e| missing(e, "No such revision."))?;
    db::documents::save_draft(&mut *tx, id, &r.content, current.user().id).await?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "document.revision_restore",
            org,
            "document",
            id,
            serde_json::json!({ "name": document.name, "version": version }),
        ),
    )
    .await?;
    let document = db::documents::get(&mut *tx, id).await?;
    let view = content_view(&mut tx, &current, org, &document).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(view))
}

/// Who may see a document. Change it with `updateDocument`.
#[utoipa::path(
    get,
    path = "/documents/{id}/access",
    tag = "documents",
    operation_id = "getDocumentAccess",
    params(("id" = String, Path, description = "Document id or short id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "Its access", body = DocumentAccessView),
        (status = NOT_FOUND, description = "No such document",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn access(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<String>,
) -> ApiResult<axum::Json<DocumentAccessView>> {
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let id = resolve(&mut conn, &id).await?;
    readable(&mut conn, &current, id).await?;
    let document = db::documents::get(&mut *conn, id).await?;
    let (users, groups) = db::documents::access_lists(&mut conn, id).await?;
    Ok(axum::Json(DocumentAccessView {
        access: document.access.into(),
        access_user_ids: users.into_iter().map(Uuid::from).collect(),
        access_group_ids: groups.into_iter().map(Uuid::from).collect(),
    }))
}

/// Whether the actor may see password `id` of `org`.
async fn password_visible(
    conn: &mut db::PgConnection,
    current: &CurrentSession,
    org: model::OrganizationId,
    id: Uuid,
) -> ApiResult<bool> {
    Ok(current
        .authorize(Action::PasswordRead, Resource::Organization(org))
        .is_ok()
        && db::passwords::visible(&mut *conn, id, viewer(current)).await?)
}

fn embedded_view(p: model::StoredPassword) -> EmbeddedPasswordView {
    EmbeddedPasswordView {
        id: p.id,
        short_id: p.short_id,
        archived: p.is_archived(),
        name: p.name,
        username: p.username,
        url: p.url,
        category: p.category,
        has_password: p.has_password,
        has_otp: p.has_otp,
    }
}

/// The passwords a document shows that the reader may see, in the order they
/// were added.
#[utoipa::path(
    get,
    path = "/documents/{id}/passwords",
    tag = "documents",
    operation_id = "listDocumentPasswords",
    params(("id" = String, Path, description = "Document id or short id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The passwords", body = Vec<EmbeddedPasswordView>),
        (status = NOT_FOUND, description = "No such document",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn passwords(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<String>,
) -> ApiResult<axum::Json<Vec<EmbeddedPasswordView>>> {
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let id = resolve(&mut conn, &id).await?;
    let org = readable(&mut conn, &current, id).await?;
    let mut out = Vec::new();
    for password in db::documents::embedded_passwords(&mut *conn, id).await? {
        if password_visible(&mut conn, &current, org, password).await? {
            out.push(embedded_view(
                db::passwords::get(&mut *conn, password).await?,
            ));
        }
    }
    Ok(axum::Json(out))
}

/// Show a password of the same organization in a document.
#[utoipa::path(
    post,
    path = "/documents/{id}/passwords",
    tag = "documents",
    operation_id = "embedDocumentPassword",
    params(("id" = Uuid, Path, description = "Document id")),
    request_body = EmbedPassword,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = CREATED, description = "Shown", body = EmbeddedPasswordView),
        (status = NOT_FOUND, description = "No such document or password",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Already shown, or archived",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn embed_password(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
    Json(body): Json<EmbedPassword>,
) -> ApiResult<impl IntoResponse> {
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let (org, document) = editable(&mut tx, &current, id).await?;
    let password = match db::passwords::get(&mut *tx, body.password_id).await {
        Ok(p) if p.organization_id == org => p,
        Ok(_) | Err(db::Error::NotFound) => {
            return Err(ApiError::not_found(
                "No such password in this organization.",
            ));
        }
        Err(e) => return Err(e.into()),
    };
    if !password_visible(&mut tx, &current, org, password.id).await? {
        return Err(ApiError::not_found(
            "No such password in this organization.",
        ));
    }
    db::documents::embed_password(&mut *tx, id, password.id, current.user().id)
        .await
        .map_err(|e| match e {
            db::Error::Conflict(code) => {
                ApiError::conflict(code, "The document shows this password already.")
            }
            other => other.into(),
        })?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "document.password_embed",
            org,
            "document",
            id,
            serde_json::json!({
                "name": document.name,
                "password": { "id": password.id, "name": password.name },
            }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((StatusCode::CREATED, axum::Json(embedded_view(password))))
}

/// Stop showing a password in a document; the password stays.
#[utoipa::path(
    delete,
    path = "/documents/{id}/passwords/{password_id}",
    tag = "documents",
    operation_id = "removeDocumentPassword",
    params(
        ("id" = Uuid, Path, description = "Document id"),
        ("password_id" = Uuid, Path, description = "Password id"),
    ),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "Removed"),
        (status = NOT_FOUND, description = "No such document, or it does not show the password",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Archived",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn remove_password(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path((id, password)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let (org, document) = editable(&mut tx, &current, id).await?;
    db::documents::remove_password(&mut *tx, id, password)
        .await
        .map_err(|e| missing(e, "The document does not show this password."))?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "document.password_remove",
            org,
            "document",
            id,
            serde_json::json!({ "name": document.name, "password": { "id": password } }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}
