// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Server-side browser sessions, keyed by the SHA-256 of the session token.

use std::net::IpAddr;

use model::{OffsetDateTime, SessionId, User, UserId};
use sqlx::PgExecutor;

use crate::{Error, users::to_user};

/// Input for a new session.
#[derive(Debug)]
pub struct NewSession<'a> {
    pub token_hash: &'a [u8; 32],
    pub user_id: UserId,
    pub csrf_token: &'a str,
    pub ip: Option<IpAddr>,
    pub user_agent: Option<&'a str>,
    pub expires_at: OffsetDateTime,
}

/// A live session with its (active) user.
#[derive(Debug, Clone)]
pub struct ActiveSession {
    pub id: SessionId,
    pub csrf_token: String,
    pub expires_at: OffsetDateTime,
    pub user: User,
}

pub async fn create<'e>(ex: impl PgExecutor<'e>, s: &NewSession<'_>) -> Result<SessionId, Error> {
    let id = SessionId::new();
    sqlx::query!(
        r#"insert into sessions (id, token_hash, user_id, csrf_token, ip, user_agent, expires_at)
           values ($1, $2, $3, $4, $5::text::inet, $6, $7)"#,
        id.as_uuid(),
        s.token_hash.as_slice(),
        s.user_id.as_uuid(),
        s.csrf_token,
        s.ip.map(|ip| ip.to_string()),
        s.user_agent,
        s.expires_at,
    )
    .execute(ex)
    .await?;
    Ok(id)
}

/// The unexpired session for a token hash, if its user is still active.
pub async fn find_active<'e>(
    ex: impl PgExecutor<'e>,
    token_hash: &[u8; 32],
) -> Result<Option<ActiveSession>, Error> {
    let row = sqlx::query!(
        r#"select s.id, s.csrf_token, s.expires_at,
                  u.id as user_id, u.short_id, u.email, u.first_name, u.last_name, u.role,
                  u.created_at, u.updated_at, u.archived_at,
                  a.updated_at as "avatar_updated_at?", u.last_login_at
           from sessions s join users u on u.id = s.user_id
           left join user_avatars a on a.user_id = u.id
           where s.token_hash = $1 and s.expires_at > now() and u.archived_at is null"#,
        token_hash.as_slice(),
    )
    .fetch_optional(ex)
    .await?;
    row.map(|r| {
        Ok(ActiveSession {
            id: SessionId::from_uuid(r.id),
            csrf_token: r.csrf_token,
            expires_at: r.expires_at,
            user: to_user(
                r.user_id,
                r.short_id,
                r.email,
                r.first_name,
                r.last_name,
                &r.role,
                r.created_at,
                r.updated_at,
                r.archived_at,
                r.avatar_updated_at,
                r.last_login_at,
            )?,
        })
    })
    .transpose()
}

/// Ends a session (logout).
pub async fn delete<'e>(ex: impl PgExecutor<'e>, id: SessionId) -> Result<(), Error> {
    sqlx::query!("delete from sessions where id = $1", id.as_uuid())
        .execute(ex)
        .await?;
    Ok(())
}

/// Ends all of a user's sessions; returns how many.
pub async fn delete_for_user<'e>(ex: impl PgExecutor<'e>, user: UserId) -> Result<u64, Error> {
    let r = sqlx::query!("delete from sessions where user_id = $1", user.as_uuid())
        .execute(ex)
        .await?;
    Ok(r.rows_affected())
}

/// Removes expired sessions; returns how many.
pub async fn delete_expired<'e>(ex: impl PgExecutor<'e>) -> Result<u64, Error> {
    let r = sqlx::query!("delete from sessions where expires_at <= now()")
        .execute(ex)
        .await?;
    Ok(r.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::{NewUser, Role};
    use sqlx::PgPool;
    use time::Duration;

    async fn user(pool: &PgPool) -> User {
        let new = NewUser::new("s@example.com", "S", "", Role::Member).unwrap();
        crate::users::create(pool, &new, "h").await.unwrap()
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn session_lifecycle(pool: PgPool) {
        let user = user(&pool).await;
        let hash = [7u8; 32];
        let id = create(
            &pool,
            &NewSession {
                token_hash: &hash,
                user_id: user.id,
                csrf_token: "csrf",
                ip: Some("192.0.2.1".parse().unwrap()),
                user_agent: Some("test"),
                expires_at: OffsetDateTime::now_utc() + Duration::hours(1),
            },
        )
        .await
        .unwrap();

        let s = find_active(&pool, &hash).await.unwrap().unwrap();
        assert_eq!(s.id, id);
        assert_eq!(s.user.id, user.id);
        assert_eq!(s.csrf_token, "csrf");
        assert!(find_active(&pool, &[8u8; 32]).await.unwrap().is_none());

        delete(&pool, id).await.unwrap();
        assert!(find_active(&pool, &hash).await.unwrap().is_none());
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn expired_sessions_are_ignored_and_purged(pool: PgPool) {
        let user = user(&pool).await;
        let hash = [9u8; 32];
        create(
            &pool,
            &NewSession {
                token_hash: &hash,
                user_id: user.id,
                csrf_token: "c",
                ip: None,
                user_agent: None,
                expires_at: OffsetDateTime::now_utc() - Duration::seconds(1),
            },
        )
        .await
        .unwrap();
        assert!(find_active(&pool, &hash).await.unwrap().is_none());
        assert_eq!(delete_expired(&pool).await.unwrap(), 1);
    }
}
