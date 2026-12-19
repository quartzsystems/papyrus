// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! A password's saved versions: listing them, reading one, and making one the
//! live version again. Their values and one-time codes are revealed by the
//! password's own reveal and code requests, given `version_id`.

use axum::extract::State;
use model::{OffsetDateTime, PasswordAccess};
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;
use zeroize::Zeroizing;

use authz::{Action, Resource};

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::Path,
    routes::passwords::{
        AccessLevel, PasswordDetail, audit, detail, readable, resolve, revision, writable,
    },
    session::{ClientIp, CurrentSession},
};

/// One saved version of a password.
#[derive(Debug, Serialize, ToSchema)]
pub struct RevisionView {
    pub id: Uuid,
    /// The nine-digit id a page addresses it by: `?version_id=123456789`.
    pub version_id: i64,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    /// Who saved it; absent once that account is gone.
    #[schema(required = true)]
    pub created_by: Option<Uuid>,
    #[schema(required = true)]
    pub created_by_name: Option<String>,
    /// It is the live version: the newest.
    pub live: bool,
}

impl RevisionView {
    fn new(r: &db::password_revisions::RevisionSummary, live: bool) -> Self {
        Self {
            id: r.id,
            version_id: r.short_id,
            created_at: r.created_at,
            created_by: r.created_by.map(Uuid::from),
            created_by_name: r.created_by_name.clone(),
            live,
        }
    }
}

/// A saved version of a password: the password as it was then.
#[derive(Debug, Serialize, ToSchema)]
pub struct PasswordRevision {
    pub revision: RevisionView,
    /// The password with this version's fields, values and access; its ids,
    /// creation and archiving are the live password's.
    pub password: PasswordDetail,
}

/// A password's saved versions, newest (the live one) first.
#[utoipa::path(
    get,
    path = "/passwords/{id}/revisions",
    tag = "passwords",
    operation_id = "listPasswordRevisions",
    params(("id" = String, Path, description = "Password id or short id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The versions", body = Vec<RevisionView>),
        (status = NOT_FOUND, description = "No such password",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<String>,
) -> ApiResult<axum::Json<Vec<RevisionView>>> {
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let id = resolve(&mut conn, &id).await?;
    readable(&mut conn, &current, id).await?;
    let revisions = db::password_revisions::list(&mut *conn, id).await?;
    Ok(axum::Json(
        revisions
            .iter()
            .enumerate()
            .map(|(i, r)| RevisionView::new(r, i == 0))
            .collect(),
    ))
}

/// The password as revision `r` saved it, on top of the live `live`.
async fn as_of(
    conn: &mut db::PgConnection,
    wrapping: &vault::DataKey,
    mut live: PasswordDetail,
    r: &db::password_revisions::Revision,
) -> ApiResult<PasswordDetail> {
    let p = &mut live.password;
    p.folder_id = r.folder_id;
    p.name.clone_from(&r.name);
    p.username.clone_from(&r.username);
    p.url.clone_from(&r.url);
    p.category.clone_from(&r.category);
    p.has_password = r.password_sealed.is_some();
    p.has_otp = r.otp_sealed.is_some();
    p.strength = r.strength;
    p.password_changed_at = r.password_changed_at;
    live.notes = match &r.notes_sealed {
        None => String::new(),
        Some(sealed) => {
            let org = model::OrganizationId::from_uuid(live.password.organization_id);
            let key = db::passwords::organization_key(conn, wrapping, org).await?;
            let notes = key
                .open(sealed, &db::passwords::notes_aad(r.password_id))
                .map_err(ApiError::internal)?;
            String::from_utf8(notes.to_vec()).map_err(ApiError::internal)?
        }
    };
    let folder = match r.folder_id {
        None => None,
        Some(f) => match db::passwords::folder(&mut *conn, f).await {
            Ok(folder) => Some(folder),
            Err(db::Error::NotFound) => None,
            Err(e) => return Err(e.into()),
        },
    };
    live.folder_short_id = folder.as_ref().map(|f| f.short_id);
    live.folder_name = folder.map(|f| f.name);
    live.access = AccessLevel::from(r.access);
    live.access_user_ids.clone_from(&r.access_user_ids);
    live.access_group_ids.clone_from(&r.access_group_ids);
    Ok(live)
}

/// One saved version of a password, by its nine-digit version id.
#[utoipa::path(
    get,
    path = "/passwords/{id}/revisions/{version_id}",
    tag = "passwords",
    operation_id = "getPasswordRevision",
    params(
        ("id" = String, Path, description = "Password id or short id"),
        ("version_id" = i64, Path, description = "The version's nine-digit id"),
    ),
    security(("session" = [])),
    responses(
        (status = OK, description = "The password as that version saved it", body = PasswordRevision),
        (status = NOT_FOUND, description = "No such password or version",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn get(
    State(state): State<AppState>,
    current: CurrentSession,
    Path((id, version_id)): Path<(String, i64)>,
) -> ApiResult<axum::Json<PasswordRevision>> {
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let id = resolve(&mut conn, &id).await?;
    readable(&mut conn, &current, id).await?;
    let r = revision(&mut conn, id, version_id).await?;
    let live = db::password_revisions::latest(&mut *conn, id).await? == Some(r.summary.short_id);
    let current_detail = detail(&mut conn, &state.organizations_key, id).await?;
    let password = as_of(&mut conn, &state.organizations_key, current_detail, &r).await?;
    Ok(axum::Json(PasswordRevision {
        revision: RevisionView::new(&r.summary, live),
        password,
    }))
}

/// Whether two sealed values of password `id` hold the same value.
fn same_value(
    key: &vault::DataKey,
    id: Uuid,
    a: Option<&[u8]>,
    b: Option<&[u8]>,
) -> ApiResult<bool> {
    let aad = db::passwords::password_aad(id);
    match (a, b) {
        (None, None) => Ok(true),
        (Some(a), Some(b)) => {
            let a = key.open(a, &aad).map_err(ApiError::internal)?;
            let b = key.open(b, &aad).map_err(ApiError::internal)?;
            Ok(Zeroizing::new(a.to_vec()) == Zeroizing::new(b.to_vec()))
        }
        _ => Ok(false),
    }
}

/// Make a saved version the live one: the password takes its fields, value,
/// one-time password, notes and access, and that is saved as a new version.
#[utoipa::path(
    post,
    path = "/passwords/{id}/revisions/{version_id}/restore",
    tag = "passwords",
    operation_id = "restorePasswordRevision",
    params(
        ("id" = Uuid, Path, description = "Password id"),
        ("version_id" = i64, Path, description = "The version's nine-digit id"),
    ),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "The password, now as that version saved it", body = PasswordDetail),
        (status = NOT_FOUND, description = "No such password or version",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "It is the live version, or the password or its organization is archived",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn restore(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path((id, version_id)): Path<(Uuid, i64)>,
) -> ApiResult<axum::Json<PasswordDetail>> {
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let org = readable(&mut tx, &current, id).await?;
    current.authorize(Action::PasswordUpdate, Resource::Organization(org))?;
    writable(&mut tx, org).await?;
    let before = db::passwords::get_for_update(&mut *tx, id).await?;
    if before.is_archived() {
        return Err(ApiError::conflict(
            "archived",
            "Archived passwords cannot be changed; restore it first.",
        ));
    }
    let r = revision(&mut tx, id, version_id).await?;
    if db::password_revisions::latest(&mut *tx, id).await? == Some(r.summary.short_id) {
        return Err(ApiError::conflict(
            "live",
            "This is the live version already.",
        ));
    }
    let key = db::passwords::organization_key(&mut tx, &state.organizations_key, org).await?;
    let current_value = db::passwords::sealed_password(&mut *tx, id).await?;
    let changed_at = if same_value(
        &key,
        id,
        current_value.as_deref(),
        r.password_sealed.as_deref(),
    )? {
        before.password_changed_at
    } else {
        Some(OffsetDateTime::now_utc())
    };
    db::password_revisions::apply(&mut tx, &r, changed_at).await?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "password.restore_version",
            org,
            "password",
            id,
            serde_json::json!({
                "version_id": version_id,
                "name": { "from": before.name, "to": r.name },
                "access": PasswordAccess::as_str(r.access),
            }),
        ),
    )
    .await?;
    db::password_revisions::record(&mut tx, id, current.user().id).await?;
    let view = detail(&mut tx, &state.organizations_key, id).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(view))
}
