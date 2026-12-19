// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Password reset links: the hash of each link's token, its user and when it
//! stops working. Used links are deleted.

use model::{OffsetDateTime, UserId};
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::Error;

/// Records a new link for `user`, replacing any earlier one, and returns
/// when it expires.
pub async fn create(
    conn: &mut sqlx::PgConnection,
    user: UserId,
    token_hash: &[u8; 32],
    sent_by: Option<UserId>,
    valid_for_minutes: i32,
) -> Result<OffsetDateTime, Error> {
    sqlx::query!(
        "delete from password_resets where user_id = $1",
        user.as_uuid()
    )
    .execute(&mut *conn)
    .await?;
    Ok(sqlx::query_scalar!(
        r#"insert into password_resets (id, user_id, token_hash, sent_by, expires_at)
           values ($1, $2, $3, $4, now() + make_interval(mins => $5))
           returning expires_at"#,
        Uuid::now_v7(),
        user.as_uuid(),
        token_hash.as_slice(),
        sent_by.map(|u| u.as_uuid()),
        valid_for_minutes,
    )
    .fetch_one(&mut *conn)
    .await?)
}

/// The user a link still works for, deleting it (and the user's other links)
/// so it works only once. `None` for an unknown, expired or used link, or an
/// archived user.
pub async fn take(
    conn: &mut sqlx::PgConnection,
    token_hash: &[u8; 32],
) -> Result<Option<UserId>, Error> {
    let user = sqlx::query_scalar!(
        r#"select r.user_id from password_resets r join users u on u.id = r.user_id
           where r.token_hash = $1 and r.expires_at > now() and u.archived_at is null
           for update of r"#,
        token_hash.as_slice(),
    )
    .fetch_optional(&mut *conn)
    .await?;
    let Some(user) = user else {
        return Ok(None);
    };
    sqlx::query!("delete from password_resets where user_id = $1", user)
        .execute(&mut *conn)
        .await?;
    Ok(Some(UserId::from_uuid(user)))
}

/// Whether a link would still work, without using it.
pub async fn is_valid<'e>(ex: impl PgExecutor<'e>, token_hash: &[u8; 32]) -> Result<bool, Error> {
    Ok(sqlx::query_scalar!(
        r#"select exists(
               select 1 from password_resets r join users u on u.id = r.user_id
               where r.token_hash = $1 and r.expires_at > now() and u.archived_at is null
           ) as "valid!""#,
        token_hash.as_slice(),
    )
    .fetch_one(ex)
    .await?)
}

/// Forgets every link of a user, such as when their password is set another way.
pub async fn delete_for_user<'e>(ex: impl PgExecutor<'e>, user: UserId) -> Result<u64, Error> {
    Ok(sqlx::query!(
        "delete from password_resets where user_id = $1",
        user.as_uuid()
    )
    .execute(ex)
    .await?
    .rows_affected())
}

/// Deletes expired links.
pub async fn delete_expired<'e>(ex: impl PgExecutor<'e>) -> Result<u64, Error> {
    Ok(
        sqlx::query!("delete from password_resets where expires_at <= now()")
            .execute(ex)
            .await?
            .rows_affected(),
    )
}
