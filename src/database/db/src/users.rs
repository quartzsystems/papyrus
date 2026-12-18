// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! User accounts.

use model::{Email, NewUser, OffsetDateTime, PersonName, Role, User, UserId};
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::Error;

/// A user with the stored password hash, for login only.
#[derive(Debug, Clone)]
pub struct Credentials {
    pub user: User,
    pub password_hash: String,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn to_user(
    id: Uuid,
    short_id: i64,
    email: String,
    first_name: String,
    last_name: String,
    role: &str,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
    archived_at: Option<OffsetDateTime>,
    avatar_updated_at: Option<OffsetDateTime>,
    last_login_at: Option<OffsetDateTime>,
) -> Result<User, Error> {
    Ok(User {
        id: UserId::from_uuid(id),
        short_id,
        email: Email::parse(&email).map_err(|e| Error::Corrupt(e.to_string()))?,
        first_name,
        last_name,
        role: role
            .parse::<Role>()
            .map_err(|e| Error::Corrupt(e.to_string()))?,
        created_at,
        updated_at,
        archived_at,
        avatar_updated_at,
        last_login_at,
    })
}

/// Builds a [`User`] from a row with the columns of `USER_COLUMNS`.
macro_rules! user_row {
    ($r:expr) => {
        to_user(
            $r.id,
            $r.short_id,
            $r.email,
            $r.first_name,
            $r.last_name,
            &$r.role,
            $r.created_at,
            $r.updated_at,
            $r.archived_at,
            $r.avatar_updated_at,
            $r.last_login_at,
        )
    };
}

/// Maps a unique violation on the e-mail address to `Conflict`.
fn email_taken(e: sqlx::Error) -> Error {
    match &e {
        sqlx::Error::Database(d)
            if d.is_unique_violation() && d.constraint() == Some("users_email_key") =>
        {
            Error::Conflict("a user with this e-mail address already exists")
        }
        _ => Error::from(e),
    }
}

/// Creates a user. Fails with `Conflict` if an active user has the e-mail
/// address.
pub async fn create<'e>(
    ex: impl PgExecutor<'e>,
    new: &NewUser,
    password_hash: &str,
) -> Result<User, Error> {
    let id = UserId::new();
    let r = sqlx::query!(
        r#"insert into users (id, email, first_name, last_name, password_hash, role)
           values ($1, $2, $3, $4, $5, $6)
           returning id, short_id, email, first_name, last_name, role, created_at, updated_at,
                     archived_at, null::timestamptz as "avatar_updated_at?", last_login_at"#,
        id.as_uuid(),
        new.email.as_str(),
        new.name.first,
        new.name.last,
        password_hash,
        new.role.as_str(),
    )
    .fetch_one(ex)
    .await
    .map_err(email_taken)?;
    user_row!(r)
}

/// Looks up an active (not archived) user and its password hash by e-mail.
pub async fn find_credentials<'e>(
    ex: impl PgExecutor<'e>,
    email: &Email,
) -> Result<Option<Credentials>, Error> {
    let row = sqlx::query!(
        r#"select u.id, u.short_id, u.email, u.first_name, u.last_name, u.role, u.password_hash,
                  u.created_at, u.updated_at, u.archived_at,
                  a.updated_at as "avatar_updated_at?", u.last_login_at
           from users u left join user_avatars a on a.user_id = u.id
           where u.email = $1 and u.archived_at is null"#,
        email.as_str(),
    )
    .fetch_optional(ex)
    .await?;
    row.map(|r| {
        let password_hash = r.password_hash.clone();
        Ok(Credentials {
            user: user_row!(r)?,
            password_hash,
        })
    })
    .transpose()
}

/// Fetches a user by id, archived or not.
pub async fn get<'e>(ex: impl PgExecutor<'e>, id: UserId) -> Result<User, Error> {
    let r = sqlx::query!(
        r#"select u.id, u.short_id, u.email, u.first_name, u.last_name, u.role,
                  u.created_at, u.updated_at, u.archived_at,
                  a.updated_at as "avatar_updated_at?", u.last_login_at
           from users u left join user_avatars a on a.user_id = u.id
           where u.id = $1"#,
        id.as_uuid(),
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    user_row!(r)
}

/// Fetches an active user by id and locks its row until the transaction ends.
/// Archived users are `NotFound`.
pub async fn get_active_for_update<'e>(ex: impl PgExecutor<'e>, id: UserId) -> Result<User, Error> {
    let r = sqlx::query!(
        r#"select u.id, u.short_id, u.email, u.first_name, u.last_name, u.role,
                  u.created_at, u.updated_at, u.archived_at,
                  (select a.updated_at from user_avatars a where a.user_id = u.id)
                      as "avatar_updated_at?",
                  u.last_login_at
           from users u
           where u.id = $1 and u.archived_at is null
           for update"#,
        id.as_uuid(),
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    user_row!(r)
}

/// All active users, by last name, first name and e-mail address.
pub async fn list_active<'e>(ex: impl PgExecutor<'e>) -> Result<Vec<User>, Error> {
    let rows = sqlx::query!(
        r#"select u.id, u.short_id, u.email, u.first_name, u.last_name, u.role,
                  u.created_at, u.updated_at, u.archived_at,
                  a.updated_at as "avatar_updated_at?", u.last_login_at
           from users u left join user_avatars a on a.user_id = u.id
           where u.archived_at is null
           order by lower(u.last_name), lower(u.first_name), u.email"#,
    )
    .fetch_all(ex)
    .await?;
    rows.into_iter().map(|r| user_row!(r)).collect()
}

/// Changes an active user's e-mail address, name and role. Fails with
/// `Conflict` if another active user has the address.
pub async fn update<'e>(
    ex: impl PgExecutor<'e>,
    id: UserId,
    email: &Email,
    name: &PersonName,
    role: Role,
) -> Result<User, Error> {
    let r = sqlx::query!(
        r#"with u as (
               update users set email = $2, first_name = $3, last_name = $4, role = $5
               where id = $1 and archived_at is null
               returning *
           )
           select u.id, u.short_id, u.email, u.first_name, u.last_name, u.role,
                  u.created_at, u.updated_at, u.archived_at,
                  a.updated_at as "avatar_updated_at?", u.last_login_at
           from u left join user_avatars a on a.user_id = u.id"#,
        id.as_uuid(),
        email.as_str(),
        name.first,
        name.last,
        role.as_str(),
    )
    .fetch_optional(ex)
    .await
    .map_err(email_taken)?
    .ok_or(Error::NotFound)?;
    user_row!(r)
}

/// Archives (deletes) an active user. The row stays for the audit log; the
/// user can no longer sign in and the e-mail address is free again.
pub async fn archive<'e>(ex: impl PgExecutor<'e>, id: UserId) -> Result<(), Error> {
    let done = sqlx::query!(
        "update users set archived_at = now() where id = $1 and archived_at is null",
        id.as_uuid(),
    )
    .execute(ex)
    .await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

/// Notes a successful sign-in and returns its time.
pub async fn record_login<'e>(
    ex: impl PgExecutor<'e>,
    id: UserId,
) -> Result<OffsetDateTime, Error> {
    let r = sqlx::query!(
        "update users set last_login_at = now() where id = $1 returning last_login_at as \"at!\"",
        id.as_uuid()
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    Ok(r.at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::PgPool;

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn create_and_find(pool: PgPool) {
        let new = NewUser::new("Admin@Example.com", "Ada", "Lovelace", Role::Admin).unwrap();
        let user = create(&pool, &new, "$argon2id$hash").await.unwrap();
        assert_eq!(user.email.as_str(), "admin@example.com");
        assert_eq!(user.first_name, "Ada");
        assert_eq!(user.last_name, "Lovelace");

        let creds = find_credentials(&pool, &new.email).await.unwrap().unwrap();
        assert_eq!(creds.user.id, user.id);
        assert_eq!(creds.password_hash, "$argon2id$hash");
        assert_eq!(get(&pool, user.id).await.unwrap(), user);
        assert!((100_000_000..1_000_000_000).contains(&user.short_id));
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn duplicate_email_is_a_conflict(pool: PgPool) {
        let new = NewUser::new("a@example.com", "A", "", Role::Member).unwrap();
        create(&pool, &new, "h").await.unwrap();
        assert!(matches!(
            create(&pool, &new, "h").await,
            Err(Error::Conflict(_))
        ));
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn list_update_archive_and_reuse_the_address(pool: PgPool) {
        let ada = create(
            &pool,
            &NewUser::new("ada@example.com", "Ada", "Lovelace", Role::Admin).unwrap(),
            "h",
        )
        .await
        .unwrap();
        let grace = create(
            &pool,
            &NewUser::new("grace@example.com", "Grace", "Hopper", Role::Member).unwrap(),
            "h",
        )
        .await
        .unwrap();
        assert_ne!(ada.short_id, grace.short_id);
        let names: Vec<_> = list_active(&pool)
            .await
            .unwrap()
            .into_iter()
            .map(|u| u.last_name)
            .collect();
        assert_eq!(names, ["Hopper", "Lovelace"]);

        assert_eq!(grace.last_login_at, None);
        record_login(&pool, grace.id).await.unwrap();
        assert!(get(&pool, grace.id).await.unwrap().last_login_at.is_some());

        let renamed = update(
            &pool,
            grace.id,
            &Email::parse("g@example.com").unwrap(),
            &PersonName::new("Grace", "Murray Hopper").unwrap(),
            Role::Admin,
        )
        .await
        .unwrap();
        assert_eq!(
            (renamed.email.as_str(), renamed.role),
            ("g@example.com", Role::Admin)
        );
        assert!(matches!(
            update(
                &pool,
                grace.id,
                &ada.email,
                &PersonName::new("G", "").unwrap(),
                Role::Member
            )
            .await,
            Err(Error::Conflict(_))
        ));

        archive(&pool, grace.id).await.unwrap();
        assert!(matches!(
            archive(&pool, grace.id).await,
            Err(Error::NotFound)
        ));
        assert!(get(&pool, grace.id).await.unwrap().archived_at.is_some());
        assert_eq!(list_active(&pool).await.unwrap().len(), 1);
        assert!(
            find_credentials(&pool, &renamed.email)
                .await
                .unwrap()
                .is_none()
        );
        assert!(matches!(
            get_active_for_update(&pool, grace.id).await,
            Err(Error::NotFound)
        ));
        // The address of a deleted user can be used again.
        create(
            &pool,
            &NewUser::new("g@example.com", "New", "", Role::Member).unwrap(),
            "h",
        )
        .await
        .unwrap();
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn unknown_user_is_not_found(pool: PgPool) {
        assert!(matches!(
            get(&pool, UserId::new()).await,
            Err(Error::NotFound)
        ));
        let email = Email::parse("nobody@example.com").unwrap();
        assert!(find_credentials(&pool, &email).await.unwrap().is_none());
    }
}
