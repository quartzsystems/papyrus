// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Passwords stored for an organization: their folders, their values and
//! their one-time codes.
//!
//! Values and TOTP secrets are sealed with the organization's data key, bound
//! to the password's id. Lists and reads never include them; revealing a value
//! or a code is its own request, and every one writes an audit row.

use std::time::{SystemTime, UNIX_EPOCH};

use axum::{
    extract::State,
    http::{StatusCode, header},
    response::{AppendHeaders, IntoResponse},
};
use db::PgConnection;
use model::{OffsetDateTime, OrganizationId, PasswordFields, StoredPassword, Strength};
use serde::{Deserialize, Deserializer, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use zeroize::Zeroizing;

use authz::{Action, Resource};

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::{Json, Path},
    routes::organizations::resolve as resolve_organization,
    session::{ClientIp, CurrentSession},
};

/// What a password is for.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PasswordType {
    General,
}

/// A stored password, without its value or one-time code.
#[derive(Debug, Serialize, ToSchema)]
pub struct PasswordView {
    pub id: Uuid,
    /// A shorter id for addresses, such as `/passwords/123456789`.
    pub short_id: i64,
    pub organization_id: Uuid,
    #[schema(required = true)]
    pub folder_id: Option<Uuid>,
    pub name: String,
    pub username: String,
    /// The sign-in address; empty without one. Without a scheme, open it with
    /// `https://` in front.
    pub url: String,
    #[serde(rename = "type")]
    pub kind: PasswordType,
    pub category: String,
    /// It has a stored value.
    pub has_password: bool,
    /// It has a TOTP secret: one-time codes are available.
    pub has_otp: bool,
    /// How strong the value was when saved: 0 (very weak) to 4 (very strong).
    #[schema(required = true, minimum = 0, maximum = 4)]
    pub strength: Option<u8>,
    /// When the value was last set or removed.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub password_changed_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub archived_at: Option<OffsetDateTime>,
}

impl From<&StoredPassword> for PasswordView {
    fn from(p: &StoredPassword) -> Self {
        Self {
            id: p.id,
            short_id: p.short_id,
            organization_id: p.organization_id.as_uuid(),
            folder_id: p.folder_id,
            name: p.name.clone(),
            username: p.username.clone(),
            url: p.url.clone(),
            kind: match p.kind {
                model::PasswordKind::General => PasswordType::General,
            },
            category: p.category.clone(),
            has_password: p.has_password,
            has_otp: p.has_otp,
            strength: p.strength,
            password_changed_at: p.password_changed_at,
            created_at: p.created_at,
            updated_at: p.updated_at,
            archived_at: p.archived_at,
        }
    }
}

/// A stored password with its notes, without its value or one-time code.
#[derive(Debug, Serialize, ToSchema)]
pub struct PasswordDetail {
    #[serde(flatten)]
    pub password: PasswordView,
    pub notes: String,
    /// The folder's name, if it is in one.
    #[schema(required = true)]
    pub folder_name: Option<String>,
}

/// A folder of passwords.
#[derive(Debug, Serialize, ToSchema)]
pub struct FolderView {
    pub id: Uuid,
    pub name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

impl From<db::passwords::Folder> for FolderView {
    fn from(f: db::passwords::Folder) -> Self {
        Self {
            id: f.id,
            name: f.name,
            created_at: f.created_at,
            updated_at: f.updated_at,
        }
    }
}

/// All of an organization's passwords and folders.
#[derive(Debug, Serialize, ToSchema)]
pub struct PasswordList {
    pub folders: Vec<FolderView>,
    /// Every password, archived ones included, by name.
    pub passwords: Vec<PasswordView>,
    /// The categories in use, for suggestions.
    pub categories: Vec<String>,
}

/// A new password.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreatePassword {
    pub name: String,
    #[serde(default)]
    pub folder_id: Option<Uuid>,
    #[serde(default)]
    pub username: String,
    /// The value to store; empty or absent for none.
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub notes: String,
    /// A TOTP secret in base32, or an `otpauth://` link with one; empty or
    /// absent for none.
    #[serde(default)]
    pub otp_secret: Option<String>,
}

/// Changes to a password. Absent fields stay as they are.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdatePassword {
    pub name: Option<String>,
    /// `null` takes it out of its folder.
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<Uuid>)]
    pub folder_id: Option<Option<Uuid>>,
    pub username: Option<String>,
    /// A new value; empty removes it.
    pub password: Option<String>,
    pub url: Option<String>,
    pub category: Option<String>,
    pub notes: Option<String>,
    /// A new TOTP secret (base32 or an `otpauth://` link); empty removes it.
    pub otp_secret: Option<String>,
}

/// Distinguishes an explicit `null` (`Some(None)`) from an absent field (`None`).
fn present<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

/// A folder's name.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct FolderBody {
    pub name: String,
}

/// A stored password's value.
#[derive(Debug, Serialize, ToSchema)]
pub struct RevealedPassword {
    pub password: String,
}

/// The current one-time code of a stored password.
#[derive(Debug, Serialize, ToSchema)]
pub struct OneTimeCode {
    /// Six digits.
    pub code: String,
    /// Seconds until the code changes.
    pub seconds_remaining: u64,
    /// Seconds each code lasts.
    pub period: u64,
}

fn audit<'a>(
    current: &CurrentSession,
    ip: Option<std::net::IpAddr>,
    action: &'a str,
    organization: OrganizationId,
    resource_type: &'a str,
    resource_id: Uuid,
    detail: serde_json::Value,
) -> db::audit::Entry<'a> {
    db::audit::Entry {
        actor_id: Some(current.user().id),
        organization_id: Some(organization),
        action,
        resource_type,
        resource_id: Some(resource_id),
        ip,
        detail,
    }
}

/// Reads a password id from the path: its id or its short id.
async fn resolve(conn: &mut PgConnection, id: &str) -> ApiResult<Uuid> {
    if let Ok(uuid) = id.parse::<Uuid>() {
        return Ok(uuid);
    }
    let short_id = id
        .parse::<i64>()
        .map_err(|_| ApiError::not_found("No such password."))?;
    db::passwords::id_for_short_id(conn, short_id)
        .await
        .map_err(|e| missing(e, "No such password."))
}

fn missing(e: db::Error, detail: &str) -> ApiError {
    match e {
        db::Error::NotFound => ApiError::not_found(detail),
        other => other.into(),
    }
}

/// The password's organization, if the actor may read it; otherwise it does
/// not exist for them.
async fn readable(
    conn: &mut PgConnection,
    current: &CurrentSession,
    id: Uuid,
) -> ApiResult<OrganizationId> {
    let org = db::passwords::organization_of(&mut *conn, id)
        .await
        .map_err(|e| missing(e, "No such password."))?;
    current
        .authorize(Action::PasswordRead, Resource::Organization(org))
        .map_err(|_| ApiError::not_found("No such password."))?;
    Ok(org)
}

/// Passwords of archived organizations are read-only.
async fn writable(conn: &mut PgConnection, org: OrganizationId) -> ApiResult<()> {
    if db::organizations::get(&mut *conn, org).await?.is_archived() {
        return Err(ApiError::conflict(
            "archived",
            "The organization is archived; its passwords cannot be changed.",
        ));
    }
    Ok(())
}

/// Parses a TOTP secret: base32, or the `secret` of an `otpauth://` link.
fn otp_secret(input: &str) -> ApiResult<authn::totp::Secret> {
    let input = input.trim();
    let encoded = if input.to_ascii_lowercase().starts_with("otpauth://") {
        input
            .split_once('?')
            .and_then(|(_, query)| {
                query
                    .split('&')
                    .filter_map(|pair| pair.split_once('='))
                    .find(|(k, _)| k.eq_ignore_ascii_case("secret"))
                    .map(|(_, v)| v)
            })
            .ok_or_else(|| ApiError::validation("otp_secret: the link has no secret."))?
    } else {
        input
    };
    match authn::totp::Secret::from_base32(encoded) {
        Some(secret) if secret.as_bytes().len() >= 5 => Ok(secret),
        _ => Err(ApiError::validation(
            "otp_secret: must be a base32 secret (letters A–Z and digits 2–7) or an otpauth:// link.",
        )),
    }
}

/// Seals a value for password `id` and scores it.
fn seal_password(key: &vault::DataKey, id: Uuid, value: &str) -> ApiResult<(Vec<u8>, u8)> {
    model::check_stored_password(value)?;
    let sealed = key
        .seal(value.as_bytes(), id.as_bytes())
        .map_err(ApiError::internal)?;
    Ok((sealed, Strength::of(value).0))
}

fn seal_otp(key: &vault::DataKey, id: Uuid, secret: &authn::totp::Secret) -> ApiResult<Vec<u8>> {
    key.seal(secret.as_bytes(), id.as_bytes())
        .map_err(ApiError::internal)
}

async fn detail(conn: &mut PgConnection, id: Uuid) -> ApiResult<PasswordDetail> {
    let p = db::passwords::get(&mut *conn, id).await?;
    let folder_name = match p.folder_id {
        Some(f) => Some(db::passwords::folder(&mut *conn, f).await?.name),
        None => None,
    };
    Ok(PasswordDetail {
        password: PasswordView::from(&p),
        notes: p.notes,
        folder_name,
    })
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

fn now_unix() -> ApiResult<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .map_err(ApiError::internal)
}

/// List an organization's passwords and folders, archived passwords included.
#[utoipa::path(
    get,
    path = "/organizations/{id}/passwords",
    tag = "passwords",
    operation_id = "listPasswords",
    params(("id" = String, Path, description = "Organization id or short id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The organization's passwords", body = PasswordList),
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
) -> ApiResult<axum::Json<PasswordList>> {
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let org = resolve_organization(&mut conn, &id).await?;
    current.authorize(Action::PasswordRead, Resource::Organization(org))?;
    let folders = db::passwords::folders(&mut *conn, org).await?;
    let passwords = db::passwords::list(&mut *conn, org).await?;
    let categories = db::passwords::categories(&mut *conn, org).await?;
    Ok(axum::Json(PasswordList {
        folders: folders.into_iter().map(FolderView::from).collect(),
        passwords: passwords.iter().map(PasswordView::from).collect(),
        categories,
    }))
}

/// Store a new password for an organization.
#[utoipa::path(
    post,
    path = "/organizations/{id}/passwords",
    tag = "passwords",
    operation_id = "createPassword",
    params(("id" = String, Path, description = "Organization id or short id")),
    request_body = CreatePassword,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = CREATED, description = "Created", body = PasswordDetail,
            headers(("location" = String, description = "URL of the new password"))),
        (status = NOT_FOUND, description = "No such organization",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The organization is archived",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid input",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(org): Path<String>,
    Json(body): Json<CreatePassword>,
) -> ApiResult<impl IntoResponse> {
    let fields = PasswordFields::new(
        &body.name,
        &body.username,
        &body.url,
        &body.category,
        &body.notes,
    )?;
    let value = Zeroizing::new(body.password.unwrap_or_default());
    let otp = match body.otp_secret.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(s) => Some(otp_secret(s)?),
    };

    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let org = resolve_organization(&mut tx, &org).await?;
    current.authorize(Action::PasswordCreate, Resource::Organization(org))?;
    writable(&mut tx, org).await?;
    let key = db::passwords::organization_key(&mut tx, &state.organizations_key, org).await?;
    let id = Uuid::now_v7();
    let sealed = if value.is_empty() {
        None
    } else {
        Some(seal_password(&key, id, &value)?)
    };
    let sealed_otp = otp.as_ref().map(|s| seal_otp(&key, id, s)).transpose()?;
    let created = db::passwords::create(
        &mut tx,
        &db::passwords::NewPassword {
            id,
            organization: org,
            folder: body.folder_id,
            fields: &fields,
            password: sealed
                .as_ref()
                .map(|(s, strength)| (s.as_slice(), *strength)),
            otp: sealed_otp.as_deref(),
        },
    )
    .await
    .map_err(folder_problem)?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "password.create",
            org,
            "password",
            id,
            serde_json::json!({
                "name": created.name,
                "folder_id": created.folder_id,
                "has_password": created.has_password,
                "has_otp": created.has_otp,
            }),
        ),
    )
    .await?;
    let view = detail(&mut tx, id).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((
        StatusCode::CREATED,
        AppendHeaders([(header::LOCATION, format!("/api/v1/passwords/{id}"))]),
        axum::Json(view),
    ))
}

/// Get one stored password, by id or short id, without its value.
#[utoipa::path(
    get,
    path = "/passwords/{id}",
    tag = "passwords",
    operation_id = "getPassword",
    params(("id" = String, Path, description = "Password id or short id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The password", body = PasswordDetail),
        (status = NOT_FOUND, description = "No such password",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn get(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<String>,
) -> ApiResult<axum::Json<PasswordDetail>> {
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let id = resolve(&mut conn, &id).await?;
    readable(&mut conn, &current, id).await?;
    Ok(axum::Json(detail(&mut conn, id).await?))
}

/// Change a stored password.
#[utoipa::path(
    patch,
    path = "/passwords/{id}",
    tag = "passwords",
    operation_id = "updatePassword",
    params(("id" = Uuid, Path, description = "Password id")),
    request_body = UpdatePassword,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Updated", body = PasswordDetail),
        (status = NOT_FOUND, description = "No such password",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "It or its organization is archived",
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
    Json(body): Json<UpdatePassword>,
) -> ApiResult<axum::Json<PasswordDetail>> {
    let new_value = body.password.map(Zeroizing::new);
    let new_otp = match body.otp_secret.as_deref().map(str::trim) {
        None => None,
        Some("") => Some(None),
        Some(s) => Some(Some(otp_secret(s)?)),
    };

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
    let fields = PasswordFields::new(
        body.name.as_deref().unwrap_or(&before.name),
        body.username.as_deref().unwrap_or(&before.username),
        body.url.as_deref().unwrap_or(&before.url),
        body.category.as_deref().unwrap_or(&before.category),
        body.notes.as_deref().unwrap_or(&before.notes),
    )?;
    let folder = body.folder_id.unwrap_or(before.folder_id);

    let mut changes = serde_json::Map::new();
    let mut note = |field: &str, from: serde_json::Value, to: serde_json::Value| {
        if from != to {
            changes.insert(field.into(), serde_json::json!({ "from": from, "to": to }));
        }
    };
    note(
        "name",
        before.name.clone().into(),
        fields.name.clone().into(),
    );
    note(
        "username",
        before.username.clone().into(),
        fields.username.clone().into(),
    );
    note("url", before.url.clone().into(), fields.url.clone().into());
    note(
        "category",
        before.category.clone().into(),
        fields.category.clone().into(),
    );
    note(
        "folder_id",
        serde_json::json!(before.folder_id),
        serde_json::json!(folder),
    );
    // Notes may hold anything; the log says only that they changed.
    let notes_changed = before.notes != fields.notes;
    if !changes.is_empty() || notes_changed {
        db::passwords::update_fields(&mut tx, id, org, folder, &fields)
            .await
            .map_err(folder_problem)?;
    }
    if notes_changed {
        changes.insert("notes".into(), "changed".into());
    }

    if new_value.is_some() || new_otp.is_some() {
        let key = db::passwords::organization_key(&mut tx, &state.organizations_key, org).await?;
        if let Some(value) = &new_value {
            let sealed = if value.is_empty() {
                None
            } else {
                Some(seal_password(&key, id, value)?)
            };
            if sealed.is_some() || before.has_password {
                db::passwords::set_password(
                    &mut *tx,
                    id,
                    sealed
                        .as_ref()
                        .map(|(s, strength)| (s.as_slice(), *strength)),
                )
                .await?;
                changes.insert(
                    "password".into(),
                    if sealed.is_some() {
                        "changed"
                    } else {
                        "removed"
                    }
                    .into(),
                );
            }
        }
        if let Some(otp) = &new_otp {
            let sealed = otp.as_ref().map(|s| seal_otp(&key, id, s)).transpose()?;
            if sealed.is_some() || before.has_otp {
                db::passwords::set_otp(&mut *tx, id, sealed.as_deref()).await?;
                changes.insert(
                    "otp".into(),
                    if sealed.is_some() {
                        "changed"
                    } else {
                        "removed"
                    }
                    .into(),
                );
            }
        }
    }

    if !changes.is_empty() {
        db::audit::record(
            &mut *tx,
            &audit(
                &current,
                ip,
                "password.update",
                org,
                "password",
                id,
                serde_json::Value::Object(changes),
            ),
        )
        .await?;
    }
    let view = detail(&mut tx, id).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(view))
}

async fn set_archived(
    state: &AppState,
    ip: Option<std::net::IpAddr>,
    current: &CurrentSession,
    id: Uuid,
    archived: bool,
) -> ApiResult<axum::Json<PasswordDetail>> {
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let org = readable(&mut tx, current, id).await?;
    current.authorize(Action::PasswordArchive, Resource::Organization(org))?;
    writable(&mut tx, org).await?;
    let before = db::passwords::get_for_update(&mut *tx, id).await?;
    if before.is_archived() == archived {
        return Err(if archived {
            ApiError::conflict("already_archived", "The password is already archived.")
        } else {
            ApiError::conflict("not_archived", "The password is not archived.")
        });
    }
    db::passwords::set_archived(&mut *tx, id, archived).await?;
    db::audit::record(
        &mut *tx,
        &audit(
            current,
            ip,
            if archived {
                "password.archive"
            } else {
                "password.restore"
            },
            org,
            "password",
            id,
            serde_json::json!({ "name": before.name }),
        ),
    )
    .await?;
    let view = detail(&mut tx, id).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(view))
}

/// Archive a stored password: kept, hidden unless asked for, and read-only.
#[utoipa::path(
    post,
    path = "/passwords/{id}/archive",
    tag = "passwords",
    operation_id = "archivePassword",
    params(("id" = Uuid, Path, description = "Password id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Archived", body = PasswordDetail),
        (status = NOT_FOUND, description = "No such password",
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
) -> ApiResult<axum::Json<PasswordDetail>> {
    set_archived(&state, ip, &current, id, true).await
}

/// Restore an archived password.
#[utoipa::path(
    post,
    path = "/passwords/{id}/restore",
    tag = "passwords",
    operation_id = "restorePassword",
    params(("id" = Uuid, Path, description = "Password id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Restored", body = PasswordDetail),
        (status = NOT_FOUND, description = "No such password",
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
) -> ApiResult<axum::Json<PasswordDetail>> {
    set_archived(&state, ip, &current, id, false).await
}

/// Reveal a stored password's value, to show or copy it. Audited.
#[utoipa::path(
    post,
    path = "/passwords/{id}/reveal",
    tag = "passwords",
    operation_id = "revealPassword",
    params(("id" = Uuid, Path, description = "Password id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "The value", body = RevealedPassword),
        (status = NOT_FOUND, description = "No such password, or it has no value",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn reveal(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<axum::response::Response> {
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let org = readable(&mut tx, &current, id).await?;
    current.authorize(Action::PasswordReveal, Resource::Organization(org))?;
    let sealed = db::passwords::sealed_password(&mut *tx, id)
        .await?
        .ok_or_else(|| ApiError::not_found("The password has no value stored."))?;
    let key = db::passwords::organization_key(&mut tx, &state.organizations_key, org).await?;
    let value = key
        .open(&sealed, id.as_bytes())
        .map_err(ApiError::internal)?;
    let value = Zeroizing::new(String::from_utf8(value.to_vec()).map_err(ApiError::internal)?);
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "password.reveal",
            org,
            "password",
            id,
            serde_json::json!({}),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(no_store(axum::Json(RevealedPassword {
        password: value.to_string(),
    })))
}

/// The current one-time code of a stored password. Audited.
#[utoipa::path(
    post,
    path = "/passwords/{id}/otp",
    tag = "passwords",
    operation_id = "passwordOneTimeCode",
    params(("id" = Uuid, Path, description = "Password id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "The current code", body = OneTimeCode),
        (status = NOT_FOUND, description = "No such password, or it has no TOTP secret",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn one_time_code(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<axum::response::Response> {
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let org = readable(&mut tx, &current, id).await?;
    current.authorize(Action::PasswordReveal, Resource::Organization(org))?;
    let sealed = db::passwords::sealed_otp(&mut *tx, id)
        .await?
        .ok_or_else(|| ApiError::not_found("The password has no one-time password."))?;
    let key = db::passwords::organization_key(&mut tx, &state.organizations_key, org).await?;
    let secret = authn::totp::Secret::from_bytes(
        &key.open(&sealed, id.as_bytes())
            .map_err(ApiError::internal)?,
    );
    let now = now_unix()?;
    let code = authn::totp::generate(&secret, now);
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "password.otp",
            org,
            "password",
            id,
            serde_json::json!({}),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(no_store(axum::Json(OneTimeCode {
        code: code.to_string(),
        seconds_remaining: authn::totp::seconds_remaining(now),
        period: authn::totp::PERIOD,
    })))
}

/// Secrets are never cached.
fn no_store(body: impl IntoResponse) -> axum::response::Response {
    (AppendHeaders([(header::CACHE_CONTROL, "no-store")]), body).into_response()
}

/// Add a folder of passwords to an organization.
#[utoipa::path(
    post,
    path = "/organizations/{id}/password-folders",
    tag = "passwords",
    operation_id = "createPasswordFolder",
    params(("id" = String, Path, description = "Organization id or short id")),
    request_body = FolderBody,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = CREATED, description = "Created", body = FolderView),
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
    current.authorize(Action::PasswordCreate, Resource::Organization(org))?;
    writable(&mut tx, org).await?;
    let folder = db::passwords::create_folder(&mut *tx, org, &name)
        .await
        .map_err(folder_problem)?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "password_folder.create",
            org,
            "password_folder",
            folder.id,
            serde_json::json!({ "name": folder.name }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((StatusCode::CREATED, axum::Json(FolderView::from(folder))))
}

/// Rename a folder of passwords.
#[utoipa::path(
    patch,
    path = "/password-folders/{id}",
    tag = "passwords",
    operation_id = "renamePasswordFolder",
    params(("id" = Uuid, Path, description = "Folder id")),
    request_body = FolderBody,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Renamed", body = FolderView),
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
) -> ApiResult<axum::Json<FolderView>> {
    let name = model::password_folder_name(&body.name)?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let before = db::passwords::folder(&mut *tx, id)
        .await
        .map_err(|e| missing(e, "No such folder."))?;
    let org = before.organization_id;
    current
        .authorize(Action::PasswordRead, Resource::Organization(org))
        .map_err(|_| ApiError::not_found("No such folder."))?;
    current.authorize(Action::PasswordUpdate, Resource::Organization(org))?;
    writable(&mut tx, org).await?;
    if before.name != name {
        db::passwords::rename_folder(&mut *tx, id, &name)
            .await
            .map_err(folder_problem)?;
        db::audit::record(
            &mut *tx,
            &audit(
                &current,
                ip,
                "password_folder.rename",
                org,
                "password_folder",
                id,
                serde_json::json!({ "name": { "from": before.name, "to": name } }),
            ),
        )
        .await?;
    }
    let after = db::passwords::folder(&mut *tx, id).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(FolderView::from(after)))
}
