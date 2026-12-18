// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! User accounts: profile pictures.

use axum::{
    body::Body,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use model::{Avatar, MAX_AVATAR_BYTES, UserId};
use uuid::Uuid;

use authz::{Action, Resource};

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::Path,
    session::{ClientIp, CurrentSession},
    views::UserView,
};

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
