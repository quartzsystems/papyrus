// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The second sign-in factor: TOTP secrets (sealed by the caller), recovery
//! code hashes and half-finished sign-ins (login challenges).
//!
//! MFA is on for a user when their `user_totp` row is confirmed. An unconfirmed
//! row older than [`ENROLLMENT_TTL_MINUTES`] counts as absent.

use std::net::IpAddr;

use model::{OffsetDateTime, UserId};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::Error;

/// How long an enrollment may wait for its confirming code.
pub const ENROLLMENT_TTL_MINUTES: i32 = 10;
/// Wrong codes in a row after which code entry is locked.
pub const LOCK_AFTER_FAILURES: i32 = 10;
/// How long code entry stays locked.
pub const LOCK_MINUTES: i32 = 15;

/// A user's TOTP row.
#[derive(Clone)]
pub struct Totp {
    pub secret_sealed: Vec<u8>,
    pub confirmed_at: Option<OffsetDateTime>,
    pub last_used_step: Option<i64>,
    pub failed_attempts: i32,
    pub locked_until: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
    /// Not confirmed, and too old to be confirmed now.
    pub enrollment_expired: bool,
}

impl std::fmt::Debug for Totp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Totp")
            .field("confirmed_at", &self.confirmed_at)
            .field("last_used_step", &self.last_used_step)
            .field("failed_attempts", &self.failed_attempts)
            .field("locked_until", &self.locked_until)
            .finish_non_exhaustive()
    }
}

impl Totp {
    pub fn is_confirmed(&self) -> bool {
        self.confirmed_at.is_some()
    }

    /// An enrollment that can still be confirmed.
    pub fn is_pending(&self) -> bool {
        self.confirmed_at.is_none() && !self.enrollment_expired
    }

    /// Code entry is locked until this time, if it is now.
    pub fn locked_until(&self, now: OffsetDateTime) -> Option<OffsetDateTime> {
        self.locked_until.filter(|t| *t > now)
    }
}

/// A user's TOTP row, if any.
pub async fn totp<'e>(ex: impl PgExecutor<'e>, user: UserId) -> Result<Option<Totp>, Error> {
    let row = sqlx::query!(
        r#"select secret_sealed, confirmed_at, last_used_step, failed_attempts, locked_until,
                  created_at,
                  (confirmed_at is null
                   and created_at <= now() - make_interval(mins => $2)) as "enrollment_expired!"
           from user_totp where user_id = $1"#,
        user.as_uuid(),
        ENROLLMENT_TTL_MINUTES,
    )
    .fetch_optional(ex)
    .await?;
    Ok(row.map(|r| Totp {
        secret_sealed: r.secret_sealed,
        confirmed_at: r.confirmed_at,
        last_used_step: r.last_used_step,
        failed_attempts: r.failed_attempts,
        locked_until: r.locked_until,
        created_at: r.created_at,
        enrollment_expired: r.enrollment_expired,
    }))
}

/// Starts (or restarts) an enrollment with a new sealed secret, replacing an
/// unconfirmed row. Returns `false`, changing nothing, if MFA is already on.
pub async fn start_enrollment<'e>(
    ex: impl PgExecutor<'e>,
    user: UserId,
    secret_sealed: &[u8],
) -> Result<bool, Error> {
    let done = sqlx::query!(
        r#"insert into user_totp (user_id, secret_sealed) values ($1, $2)
           on conflict (user_id) do update
               set secret_sealed = excluded.secret_sealed, confirmed_at = null,
                   last_used_step = null, failed_attempts = 0, locked_until = null,
                   created_at = now()
               where user_totp.confirmed_at is null"#,
        user.as_uuid(),
        secret_sealed,
    )
    .execute(ex)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Confirms a pending enrollment with the step of the code that proved it.
/// Returns `false` if there is no pending enrollment (none, expired or
/// already confirmed).
pub async fn confirm<'e>(ex: impl PgExecutor<'e>, user: UserId, step: i64) -> Result<bool, Error> {
    let done = sqlx::query!(
        r#"update user_totp set confirmed_at = now(), last_used_step = $2, failed_attempts = 0
           where user_id = $1 and confirmed_at is null
             and created_at > now() - make_interval(mins => $3)"#,
        user.as_uuid(),
        step,
        ENROLLMENT_TTL_MINUTES,
    )
    .execute(ex)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Accepts a code for `step`: records it as the last used step and clears the
/// failure count, unless the step is not newer than the last one (a replay),
/// in which case it returns `false` and changes nothing.
pub async fn accept_step<'e>(
    ex: impl PgExecutor<'e>,
    user: UserId,
    step: i64,
) -> Result<bool, Error> {
    let done = sqlx::query!(
        r#"update user_totp set last_used_step = $2, failed_attempts = 0, locked_until = null
           where user_id = $1 and confirmed_at is not null
             and (last_used_step is null or last_used_step < $2)"#,
        user.as_uuid(),
        step,
    )
    .execute(ex)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Clears the failure count after a successful recovery code.
pub async fn clear_failures<'e>(ex: impl PgExecutor<'e>, user: UserId) -> Result<(), Error> {
    sqlx::query!(
        "update user_totp set failed_attempts = 0, locked_until = null where user_id = $1",
        user.as_uuid(),
    )
    .execute(ex)
    .await?;
    Ok(())
}

/// Counts a wrong code. The [`LOCK_AFTER_FAILURES`]th in a row locks code
/// entry for [`LOCK_MINUTES`] and starts the count again. Returns the lock,
/// if this failure set one.
pub async fn record_failure<'e>(
    ex: impl PgExecutor<'e>,
    user: UserId,
) -> Result<Option<OffsetDateTime>, Error> {
    let row = sqlx::query!(
        r#"update user_totp
           set failed_attempts = case when failed_attempts + 1 >= $2 then 0
                                      else failed_attempts + 1 end,
               locked_until = case when failed_attempts + 1 >= $2
                                   then now() + make_interval(mins => $3)
                                   else locked_until end
           where user_id = $1
           returning (failed_attempts = 0) as "locked!", locked_until"#,
        user.as_uuid(),
        LOCK_AFTER_FAILURES,
        LOCK_MINUTES,
    )
    .fetch_optional(ex)
    .await?;
    Ok(row.filter(|r| r.locked).and_then(|r| r.locked_until))
}

/// Replaces all of a user's recovery codes with these hashes.
pub async fn replace_recovery_codes(
    conn: &mut PgConnection,
    user: UserId,
    hashes: &[[u8; 32]],
) -> Result<(), Error> {
    sqlx::query!(
        "delete from user_recovery_codes where user_id = $1",
        user.as_uuid()
    )
    .execute(&mut *conn)
    .await?;
    let ids: Vec<Uuid> = hashes.iter().map(|_| Uuid::now_v7()).collect();
    let hashes: Vec<Vec<u8>> = hashes.iter().map(|h| h.to_vec()).collect();
    sqlx::query!(
        "insert into user_recovery_codes (id, user_id, code_hash)
         select unnest($2::uuid[]), $1, unnest($3::bytea[])",
        user.as_uuid(),
        &ids,
        &hashes,
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Uses up one of the user's recovery codes. Returns `false` if the hash is
/// not one of their unused codes.
pub async fn use_recovery_code<'e>(
    ex: impl PgExecutor<'e>,
    user: UserId,
    hash: &[u8; 32],
) -> Result<bool, Error> {
    let done = sqlx::query!(
        "update user_recovery_codes set used_at = now()
         where user_id = $1 and code_hash = $2 and used_at is null",
        user.as_uuid(),
        hash.as_slice(),
    )
    .execute(ex)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Unused recovery codes the user has left.
pub async fn recovery_codes_remaining<'e>(
    ex: impl PgExecutor<'e>,
    user: UserId,
) -> Result<i64, Error> {
    Ok(sqlx::query_scalar!(
        r#"select count(*) as "n!" from user_recovery_codes
           where user_id = $1 and used_at is null"#,
        user.as_uuid(),
    )
    .fetch_one(ex)
    .await?)
}

/// What was removed by [`remove_all`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Removed {
    /// The user had MFA on (a confirmed authenticator).
    pub had_mfa: bool,
    pub recovery_codes: u64,
}

/// Removes the user's TOTP row, recovery codes and login challenges: MFA off.
pub async fn remove_all(conn: &mut PgConnection, user: UserId) -> Result<Removed, Error> {
    let had_mfa = sqlx::query_scalar!(
        r#"delete from user_totp where user_id = $1 returning (confirmed_at is not null) as "c!""#,
        user.as_uuid()
    )
    .fetch_optional(&mut *conn)
    .await?
    .unwrap_or(false);
    let codes = sqlx::query!(
        "delete from user_recovery_codes where user_id = $1",
        user.as_uuid()
    )
    .execute(&mut *conn)
    .await?
    .rows_affected();
    delete_challenges_for_user(&mut *conn, user).await?;
    Ok(Removed {
        had_mfa,
        recovery_codes: codes,
    })
}

/// Input for a new login challenge.
#[derive(Debug)]
pub struct NewChallenge<'a> {
    pub token_hash: &'a [u8; 32],
    pub user_id: UserId,
    pub ip: Option<IpAddr>,
    pub user_agent: Option<&'a str>,
    pub expires_at: OffsetDateTime,
}

/// A sign-in waiting for its second factor.
#[derive(Debug, Clone)]
pub struct Challenge {
    pub id: Uuid,
    pub user_id: UserId,
    pub attempts: i32,
    pub expires_at: OffsetDateTime,
}

/// Starts a challenge, replacing any earlier one of the user's.
pub async fn create_challenge(
    conn: &mut PgConnection,
    c: &NewChallenge<'_>,
) -> Result<Uuid, Error> {
    delete_challenges_for_user(&mut *conn, c.user_id).await?;
    let id = Uuid::now_v7();
    sqlx::query!(
        r#"insert into login_challenges (id, token_hash, user_id, ip, user_agent, expires_at)
           values ($1, $2, $3, $4::text::inet, $5, $6)"#,
        id,
        c.token_hash.as_slice(),
        c.user_id.as_uuid(),
        c.ip.map(|ip| ip.to_string()),
        c.user_agent,
        c.expires_at,
    )
    .execute(&mut *conn)
    .await?;
    Ok(id)
}

/// The unexpired challenge for a token hash, if its user is still active.
pub async fn find_challenge<'e>(
    ex: impl PgExecutor<'e>,
    token_hash: &[u8; 32],
) -> Result<Option<Challenge>, Error> {
    let row = sqlx::query!(
        r#"select c.id, c.user_id, c.attempts, c.expires_at
           from login_challenges c join users u on u.id = c.user_id
           where c.token_hash = $1 and c.expires_at > now() and u.archived_at is null"#,
        token_hash.as_slice(),
    )
    .fetch_optional(ex)
    .await?;
    Ok(row.map(|r| Challenge {
        id: r.id,
        user_id: UserId::from_uuid(r.user_id),
        attempts: r.attempts,
        expires_at: r.expires_at,
    }))
}

/// Counts a wrong code against a challenge; returns the attempts so far.
pub async fn count_challenge_attempt<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<i32, Error> {
    Ok(sqlx::query_scalar!(
        "update login_challenges set attempts = attempts + 1 where id = $1 returning attempts",
        id
    )
    .fetch_optional(ex)
    .await?
    .unwrap_or(i32::MAX))
}

pub async fn delete_challenge<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<(), Error> {
    sqlx::query!("delete from login_challenges where id = $1", id)
        .execute(ex)
        .await?;
    Ok(())
}

pub async fn delete_challenges_for_user<'e>(
    ex: impl PgExecutor<'e>,
    user: UserId,
) -> Result<u64, Error> {
    let r = sqlx::query!(
        "delete from login_challenges where user_id = $1",
        user.as_uuid()
    )
    .execute(ex)
    .await?;
    Ok(r.rows_affected())
}

/// Removes expired challenges; returns how many.
pub async fn delete_expired_challenges<'e>(ex: impl PgExecutor<'e>) -> Result<u64, Error> {
    let r = sqlx::query!("delete from login_challenges where expires_at <= now()")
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

    async fn user(pool: &PgPool) -> UserId {
        let new = NewUser::new("m@example.com", "M", "", Role::ReadOnly).unwrap();
        crate::users::create(&mut pool.acquire().await.unwrap(), &new, "h")
            .await
            .unwrap()
            .id
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn enrollment_confirmation_and_replay(pool: PgPool) {
        let u = user(&pool).await;
        assert!(totp(&pool, u).await.unwrap().is_none());
        assert!(start_enrollment(&pool, u, b"sealed-1").await.unwrap());
        let t = totp(&pool, u).await.unwrap().unwrap();
        assert!(t.is_pending() && !t.is_confirmed());
        assert!(!crate::users::get(&pool, u).await.unwrap().mfa_enabled);
        // Restarting replaces the secret.
        assert!(start_enrollment(&pool, u, b"sealed-2").await.unwrap());
        assert_eq!(
            totp(&pool, u).await.unwrap().unwrap().secret_sealed,
            b"sealed-2"
        );

        assert!(confirm(&pool, u, 100).await.unwrap());
        assert!(!confirm(&pool, u, 101).await.unwrap());
        assert!(crate::users::get(&pool, u).await.unwrap().mfa_enabled);
        // Confirmed: a new enrollment changes nothing.
        assert!(!start_enrollment(&pool, u, b"sealed-3").await.unwrap());
        assert_eq!(
            totp(&pool, u).await.unwrap().unwrap().secret_sealed,
            b"sealed-2"
        );

        assert!(!accept_step(&pool, u, 100).await.unwrap());
        assert!(!accept_step(&pool, u, 99).await.unwrap());
        assert!(accept_step(&pool, u, 101).await.unwrap());
        assert_eq!(
            totp(&pool, u).await.unwrap().unwrap().last_used_step,
            Some(101)
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn stale_enrollments_expire(pool: PgPool) {
        let u = user(&pool).await;
        start_enrollment(&pool, u, b"s").await.unwrap();
        sqlx::query("update user_totp set created_at = now() - interval '11 minutes'")
            .execute(&pool)
            .await
            .unwrap();
        let t = totp(&pool, u).await.unwrap().unwrap();
        assert!(t.enrollment_expired && !t.is_pending());
        assert!(!confirm(&pool, u, 1).await.unwrap());
        assert!(start_enrollment(&pool, u, b"s").await.unwrap());
        assert!(totp(&pool, u).await.unwrap().unwrap().is_pending());
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn failures_lock_after_ten(pool: PgPool) {
        let u = user(&pool).await;
        start_enrollment(&pool, u, b"s").await.unwrap();
        confirm(&pool, u, 1).await.unwrap();
        for _ in 0..LOCK_AFTER_FAILURES - 1 {
            assert!(record_failure(&pool, u).await.unwrap().is_none());
        }
        let lock = record_failure(&pool, u).await.unwrap().unwrap();
        let t = totp(&pool, u).await.unwrap().unwrap();
        assert!(t.locked_until(OffsetDateTime::now_utc()).is_some());
        assert_eq!(t.locked_until, Some(lock));
        assert_eq!(t.failed_attempts, 0);
        assert!(accept_step(&pool, u, 2).await.unwrap());
        assert!(
            totp(&pool, u)
                .await
                .unwrap()
                .unwrap()
                .locked_until
                .is_none()
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn recovery_codes_are_single_use(pool: PgPool) {
        let u = user(&pool).await;
        let hashes = [[1u8; 32], [2u8; 32]];
        replace_recovery_codes(&mut pool.acquire().await.unwrap(), u, &hashes)
            .await
            .unwrap();
        assert_eq!(recovery_codes_remaining(&pool, u).await.unwrap(), 2);
        assert!(use_recovery_code(&pool, u, &[1u8; 32]).await.unwrap());
        assert!(!use_recovery_code(&pool, u, &[1u8; 32]).await.unwrap());
        assert!(!use_recovery_code(&pool, u, &[3u8; 32]).await.unwrap());
        assert_eq!(recovery_codes_remaining(&pool, u).await.unwrap(), 1);
        replace_recovery_codes(&mut pool.acquire().await.unwrap(), u, &[[4u8; 32]])
            .await
            .unwrap();
        assert!(!use_recovery_code(&pool, u, &[2u8; 32]).await.unwrap());
        assert_eq!(recovery_codes_remaining(&pool, u).await.unwrap(), 1);
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn challenges_replace_expire_and_are_removed(pool: PgPool) {
        let u = user(&pool).await;
        let mut conn = pool.acquire().await.unwrap();
        let later = OffsetDateTime::now_utc() + Duration::minutes(5);
        let new = |hash| NewChallenge {
            token_hash: hash,
            user_id: u,
            ip: None,
            user_agent: None,
            expires_at: later,
        };
        create_challenge(&mut conn, &new(&[1u8; 32])).await.unwrap();
        let id = create_challenge(&mut conn, &new(&[2u8; 32])).await.unwrap();
        assert!(find_challenge(&pool, &[1u8; 32]).await.unwrap().is_none());
        let c = find_challenge(&pool, &[2u8; 32]).await.unwrap().unwrap();
        assert_eq!((c.id, c.user_id, c.attempts), (id, u, 0));
        assert_eq!(count_challenge_attempt(&pool, id).await.unwrap(), 1);

        sqlx::query("update login_challenges set expires_at = now() - interval '1 second'")
            .execute(&pool)
            .await
            .unwrap();
        assert!(find_challenge(&pool, &[2u8; 32]).await.unwrap().is_none());
        assert_eq!(delete_expired_challenges(&pool).await.unwrap(), 1);

        start_enrollment(&pool, u, b"s").await.unwrap();
        confirm(&pool, u, 1).await.unwrap();
        replace_recovery_codes(&mut conn, u, &[[9u8; 32]])
            .await
            .unwrap();
        create_challenge(&mut conn, &new(&[3u8; 32])).await.unwrap();
        let removed = remove_all(&mut conn, u).await.unwrap();
        assert_eq!(
            removed,
            Removed {
                had_mfa: true,
                recovery_codes: 1
            }
        );
        assert!(totp(&pool, u).await.unwrap().is_none());
        assert!(find_challenge(&pool, &[3u8; 32]).await.unwrap().is_none());
        assert!(!remove_all(&mut conn, u).await.unwrap().had_mfa);
    }
}
