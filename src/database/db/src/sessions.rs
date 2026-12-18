// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Server-side browser sessions, keyed by the SHA-256 of the session token.

use std::net::IpAddr;

use model::{
    Access, DEFAULT_IDLE_TIMEOUT_MINUTES, OffsetDateTime, OrganizationId, PermissionSet, SessionId,
    User, UserId,
};
use sqlx::PgExecutor;

use crate::{Error, users::user_row};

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
    /// When the session was last used, to the minute: see [`touch`].
    pub last_seen_at: OffsetDateTime,
    pub user: User,
    /// What the user may do, as of this request.
    pub access: Access,
    /// A second factor is required of this user: by the instance setting or
    /// their own account's (read with the session).
    pub require_mfa: bool,
    /// The user's password was set by someone else: until they choose their
    /// own, the session reaches only the password change.
    pub password_change_required: bool,
}

impl ActiveSession {
    /// MFA is required of this user and they have not set it up yet: until
    /// they do, the session reaches only the enrollment routes.
    pub fn mfa_enrollment_required(&self) -> bool {
        self.require_mfa && !self.user.mfa_enabled
    }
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

/// The unexpired session for a token hash, if its user is still active and it
/// was used within the instance's idle timeout.
pub async fn find_active<'e>(
    ex: impl PgExecutor<'e>,
    token_hash: &[u8; 32],
) -> Result<Option<ActiveSession>, Error> {
    let row = sqlx::query!(
        r#"select s.id as session_id, s.csrf_token, s.expires_at, s.last_seen_at,
                  u.id, u.short_id, u.email, u.first_name, u.last_name, u.role, u.custom_role_id,
                  u.all_organizations, u.created_at, u.updated_at, u.archived_at,
                  (select a.updated_at from user_avatars a
                   where a.user_id = u.id) as "avatar_updated_at?", u.last_login_at,
                  array(select uo.organization_id from user_organizations uo
                        where uo.user_id = u.id order by uo.organization_id) as "organization_ids!",
                  array(select gm.group_id from group_members gm
                        where gm.user_id = u.id order by gm.group_id) as "group_ids!",
                  exists(select 1 from user_totp t
                         where t.user_id = u.id and t.confirmed_at is not null) as "mfa_enabled!",
                  u.mfa_required, u.password_change_required,
                  (u.mfa_required
                   or coalesce((select (st.value ->> 'require_mfa')::boolean from settings st
                                where st.key = 'security'), false)) as "require_mfa!",
                  (select r.permissions from roles r
                   where r.id = u.custom_role_id) as "custom_permissions?",
                  array(select go.organization_id
                        from group_members gm join group_organizations go on go.group_id = gm.group_id
                        where gm.user_id = u.id) as "group_organization_ids!"
           -- Scalar subqueries rather than left joins: their nullability does
           -- not depend on the query plan, so `.sqlx/` is the same whether it
           -- is prepared against an empty database (CI) or a populated one.
           from sessions s join users u on u.id = s.user_id
           where s.token_hash = $1 and s.expires_at > now() and u.archived_at is null
             and s.last_seen_at > now() - make_interval(mins => (select coalesce(
                   (select (st.value ->> 'idle_timeout_minutes')::int from settings st
                    where st.key = 'security'), $2)))"#,
        token_hash.as_slice(),
        i32::from(DEFAULT_IDLE_TIMEOUT_MINUTES),
    )
    .fetch_optional(ex)
    .await?;
    let Some(r) = row else { return Ok(None) };
    let custom = PermissionSet::parse(r.custom_permissions.as_deref().unwrap_or_default())
        .map_err(|e| Error::Corrupt(e.to_string()))?;
    let group_organizations: Vec<OrganizationId> = r
        .group_organization_ids
        .iter()
        .copied()
        .map(OrganizationId::from_uuid)
        .collect();
    let (id, csrf_token, expires_at, last_seen_at) = (
        r.session_id,
        r.csrf_token.clone(),
        r.expires_at,
        r.last_seen_at,
    );
    let require_mfa = r.require_mfa;
    let password_change_required = r.password_change_required;
    let user = user_row!(r)?;
    let access = Access::for_user(&user, custom, group_organizations);
    Ok(Some(ActiveSession {
        id: SessionId::from_uuid(id),
        csrf_token,
        expires_at,
        last_seen_at,
        user,
        access,
        require_mfa,
        password_change_required,
    }))
}

/// Records that the session was used, if that was not already done in the
/// last minute: one write a minute per session, not one per request.
pub async fn touch<'e>(ex: impl PgExecutor<'e>, s: &ActiveSession) -> Result<(), Error> {
    if OffsetDateTime::now_utc() - s.last_seen_at < time::Duration::minutes(1) {
        return Ok(());
    }
    sqlx::query!(
        "update sessions set last_seen_at = now()
         where id = $1 and last_seen_at < now() - interval '1 minute'",
        s.id.as_uuid()
    )
    .execute(ex)
    .await?;
    Ok(())
}

/// One of a user's live sessions, as they see it in their list.
#[derive(Debug, Clone)]
pub struct SessionSummary {
    pub id: SessionId,
    pub created_at: OffsetDateTime,
    pub last_seen_at: OffsetDateTime,
    pub ip: Option<IpAddr>,
    pub user_agent: Option<String>,
}

/// A user's live sessions (unexpired and not idle), most recently used first.
pub async fn list_for_user<'e>(
    ex: impl PgExecutor<'e>,
    user: UserId,
) -> Result<Vec<SessionSummary>, Error> {
    let rows = sqlx::query!(
        r#"select id, created_at, last_seen_at, host(ip) as ip, user_agent
           from sessions
           where user_id = $1 and expires_at > now()
             and last_seen_at > now() - make_interval(mins => (select coalesce(
                   (select (st.value ->> 'idle_timeout_minutes')::int from settings st
                    where st.key = 'security'), $2)))
           order by last_seen_at desc, created_at desc"#,
        user.as_uuid(),
        i32::from(DEFAULT_IDLE_TIMEOUT_MINUTES),
    )
    .fetch_all(ex)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| SessionSummary {
            id: SessionId::from_uuid(r.id),
            created_at: r.created_at,
            last_seen_at: r.last_seen_at,
            ip: r.ip.and_then(|ip| ip.parse().ok()),
            user_agent: r.user_agent,
        })
        .collect())
}

/// Ends one of `user`'s sessions; `false` if they have none with this id.
pub async fn delete_owned<'e>(
    ex: impl PgExecutor<'e>,
    id: SessionId,
    user: UserId,
) -> Result<bool, Error> {
    let r = sqlx::query!(
        "delete from sessions where id = $1 and user_id = $2",
        id.as_uuid(),
        user.as_uuid()
    )
    .execute(ex)
    .await?;
    Ok(r.rows_affected() == 1)
}

/// Ends a session (logout).
pub async fn delete<'e>(ex: impl PgExecutor<'e>, id: SessionId) -> Result<(), Error> {
    sqlx::query!("delete from sessions where id = $1", id.as_uuid())
        .execute(ex)
        .await?;
    Ok(())
}

/// Ends a user's sessions other than `keep`; returns how many.
pub async fn delete_others<'e>(
    ex: impl PgExecutor<'e>,
    user: UserId,
    keep: SessionId,
) -> Result<u64, Error> {
    let r = sqlx::query!(
        "delete from sessions where user_id = $1 and id <> $2",
        user.as_uuid(),
        keep.as_uuid()
    )
    .execute(ex)
    .await?;
    Ok(r.rows_affected())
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
        let new = NewUser::new("s@example.com", "S", "", Role::ReadOnly).unwrap();
        crate::users::create(&mut pool.acquire().await.unwrap(), &new, "h")
            .await
            .unwrap()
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
