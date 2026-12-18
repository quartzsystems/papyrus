// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! User accounts: managing them (administrators) and profile pictures.

use axum::{
    body::Body,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use model::{Avatar, Email, MAX_AVATAR_BYTES, NewUser, PersonName, Role, UserId, ValidationError};
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

use authz::{Action, Resource};

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::{Json, Path},
    session::{ClientIp, CurrentSession},
    views::{RoleView, UserView},
};

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateUser {
    pub email: String,
    /// Not empty.
    pub first_name: String,
    /// May be empty.
    #[serde(default)]
    pub last_name: String,
    pub role: RoleView,
    /// The first password, at least 12 characters. The user can sign in with
    /// it right away.
    pub password: String,
}

/// Partial update: omitted fields are unchanged.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateUser {
    pub email: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    /// You cannot change your own role.
    pub role: Option<RoleView>,
}

fn audit<'a>(
    current: &CurrentSession,
    ip: Option<std::net::IpAddr>,
    action: &'a str,
    user: UserId,
    detail: serde_json::Value,
) -> db::audit::Entry<'a> {
    db::audit::Entry {
        actor_id: Some(current.user().id),
        organization_id: None,
        action,
        resource_type: "user",
        resource_id: Some(user.as_uuid()),
        ip,
        detail,
    }
}

/// All active users, by last name.
#[utoipa::path(
    get,
    path = "/users",
    tag = "users",
    operation_id = "listUsers",
    security(("session" = [])),
    responses(
        (status = OK, description = "The users", body = [UserView]),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not an administrator",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    current: CurrentSession,
) -> ApiResult<axum::Json<Vec<UserView>>> {
    current.authorize(Action::UserList, Resource::Instance)?;
    let users = db::users::list_active(&state.pool).await?;
    Ok(axum::Json(users.iter().map(UserView::from).collect()))
}

/// Create a user who can sign in with the given password.
#[utoipa::path(
    post,
    path = "/users",
    tag = "users",
    operation_id = "createUser",
    request_body = CreateUser,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = CREATED, description = "Created", body = UserView,
            headers(("location" = String, description = "URL of the new user"))),
        (status = FORBIDDEN, description = "Not an administrator",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The e-mail address is taken",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid input",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Json(body): Json<CreateUser>,
) -> ApiResult<impl IntoResponse> {
    current.authorize(Action::UserCreate, Resource::Instance)?;
    let new = NewUser::new(
        &body.email,
        &body.first_name,
        &body.last_name,
        body.role.into(),
    )?;
    authn::check_password_policy(&body.password)
        .map_err(|e| ValidationError::new("password", e.to_string()))?;
    let password = body.password;
    let hash = tokio::task::spawn_blocking(move || authn::hash_password(&password))
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::internal)?;

    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let user = db::users::create(&mut *tx, &new, &hash)
        .await
        .map_err(email_conflict)?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "user.create",
            user.id,
            serde_json::json!({ "email": user.email.as_str(), "role": user.role.as_str() }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, format!("/api/v1/users/{}", user.id))],
        axum::Json(UserView::from(&user)),
    ))
}

/// Change a user's e-mail address, name or role.
#[utoipa::path(
    patch,
    path = "/users/{id}",
    tag = "users",
    operation_id = "updateUser",
    params(("id" = Uuid, Path, description = "User id")),
    request_body = UpdateUser,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Updated", body = UserView),
        (status = FORBIDDEN, description = "Not an administrator",
            body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such user",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The e-mail address is taken, or you tried to change your own role",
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
    Json(body): Json<UpdateUser>,
) -> ApiResult<axum::Json<UserView>> {
    let id = UserId::from_uuid(id);
    current.authorize(Action::UserUpdate, Resource::User(id))?;

    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let before = db::users::get_active_for_update(&mut *tx, id).await?;
    let email = match &body.email {
        Some(e) => Email::parse(e)?,
        None => before.email.clone(),
    };
    let name = PersonName::new(
        body.first_name.as_deref().unwrap_or(&before.first_name),
        body.last_name.as_deref().unwrap_or(&before.last_name),
    )?;
    let role = body.role.map_or(before.role, Role::from);
    // So there is always an administrator: nobody can demote themselves.
    if id == current.user().id && role != before.role {
        return Err(ApiError::conflict(
            "own_role",
            "You cannot change your own role.",
        ));
    }

    let mut changes = serde_json::Map::new();
    if email != before.email {
        changes.insert(
            "email".into(),
            serde_json::json!({ "from": before.email.as_str(), "to": email.as_str() }),
        );
    }
    if name.first != before.first_name || name.last != before.last_name {
        changes.insert(
            "name".into(),
            serde_json::json!({
                "from": [before.first_name, before.last_name],
                "to": [name.first, name.last],
            }),
        );
    }
    if role != before.role {
        changes.insert(
            "role".into(),
            serde_json::json!({ "from": before.role.as_str(), "to": role.as_str() }),
        );
    }
    if changes.is_empty() {
        return Ok(axum::Json(UserView::from(&before)));
    }
    let after = db::users::update(&mut *tx, id, &email, &name, role)
        .await
        .map_err(email_conflict)?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "user.update",
            id,
            serde_json::Value::Object(changes),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(UserView::from(&after)))
}

/// Delete a user: they can no longer sign in and are signed out everywhere.
/// The account is archived, not erased, so the audit log keeps its name; the
/// e-mail address can be used for a new user.
#[utoipa::path(
    delete,
    path = "/users/{id}",
    tag = "users",
    operation_id = "deleteUser",
    params(("id" = Uuid, Path, description = "User id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "Deleted"),
        (status = FORBIDDEN, description = "Not an administrator",
            body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such user",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "You tried to delete your own account",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn delete(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let id = UserId::from_uuid(id);
    current.authorize(Action::UserDelete, Resource::User(id))?;
    if id == current.user().id {
        return Err(ApiError::conflict(
            "own_account",
            "You cannot delete your own account.",
        ));
    }

    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let user = db::users::get_active_for_update(&mut *tx, id).await?;
    db::users::archive(&mut *tx, id).await?;
    let sessions = db::sessions::delete_for_user(&mut *tx, id).await?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "user.delete",
            id,
            serde_json::json!({ "email": user.email.as_str(), "sessions_ended": sessions }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}

/// A taken e-mail address, as a conflict the UI can show at the field.
fn email_conflict(e: db::Error) -> ApiError {
    match e {
        db::Error::Conflict(_) => ApiError::conflict(
            "email_taken",
            "Another user already has this e-mail address.",
        ),
        other => other.into(),
    }
}

/// A user's profile picture. The URL comes from `avatar_url` and changes with
/// the picture, so the response may be cached for good.
#[utoipa::path(
    get,
    path = "/users/{id}/avatar",
    tag = "users",
    operation_id = "getUserAvatar",
    params(("id" = Uuid, Path, description = "User id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The picture",
            content(
                (Vec<u8> = "image/png"),
                (Vec<u8> = "image/jpeg"),
                (Vec<u8> = "image/webp"),
            )),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such user, or the user has the default picture",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn avatar(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<Response> {
    let id = UserId::from_uuid(id);
    current.authorize(Action::UserAvatarRead, Resource::User(id))?;
    let stored = db::avatars::get(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::not_found("This user has no profile picture."))?;
    Ok((
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static(stored.format.content_type()),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, max-age=31536000, immutable"),
            ),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
            // Opened on its own, the image may do nothing but show.
            (
                header::CONTENT_SECURITY_POLICY,
                HeaderValue::from_static("default-src 'none'; sandbox"),
            ),
        ],
        stored.data,
    )
        .into_response())
}

/// Set or replace your profile picture. The body is the image itself: PNG,
/// JPEG or WebP, at most 512 KiB. The format is read from the file, whatever
/// the Content-Type says.
#[utoipa::path(
    put,
    path = "/me/avatar",
    tag = "users",
    operation_id = "setMyAvatar",
    request_body(
        description = "The image file",
        content(
            (Vec<u8> = "image/png"),
            (Vec<u8> = "image/jpeg"),
            (Vec<u8> = "image/webp"),
        )
    ),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "The user, with the new avatar_url", body = UserView),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
        (status = PAYLOAD_TOO_LARGE, description = "The image is larger than 512 KiB",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "The file is not a PNG, JPEG or WebP image",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn set_my_avatar(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    body: Body,
) -> ApiResult<axum::Json<UserView>> {
    let id = current.user().id;
    current.authorize(Action::UserAvatarUpdate, Resource::User(id))?;
    let data = axum::body::to_bytes(body, MAX_AVATAR_BYTES)
        .await
        .map_err(|_| {
            ApiError::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "too_large",
                format!("The image is larger than {} KiB.", MAX_AVATAR_BYTES / 1024),
            )
        })?;
    let avatar = Avatar::new(data.to_vec())?;

    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    db::avatars::set(&mut *tx, id, &avatar).await?;
    db::audit::record(
        &mut *tx,
        &db::audit::Entry {
            actor_id: Some(id),
            organization_id: None,
            action: "user.avatar_set",
            resource_type: "user",
            resource_id: Some(id.as_uuid()),
            ip,
            detail: serde_json::json!({
                "content_type": avatar.format().content_type(),
                "bytes": avatar.data().len(),
            }),
        },
    )
    .await?;
    let user = db::users::get(&mut *tx, id).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(UserView::from(&user)))
}

/// Remove your profile picture, going back to the default one. Succeeds
/// whether or not you had one.
#[utoipa::path(
    delete,
    path = "/me/avatar",
    tag = "users",
    operation_id = "removeMyAvatar",
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "The default picture is in use"),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn remove_my_avatar(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
) -> ApiResult<StatusCode> {
    let id = current.user().id;
    current.authorize(Action::UserAvatarUpdate, Resource::User(id))?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    if db::avatars::remove(&mut *tx, id).await? {
        db::audit::record(
            &mut *tx,
            &db::audit::Entry {
                actor_id: Some(id),
                organization_id: None,
                action: "user.avatar_remove",
                resource_type: "user",
                resource_id: Some(id.as_uuid()),
                ip,
                detail: serde_json::json!({}),
            },
        )
        .await?;
    }
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}
