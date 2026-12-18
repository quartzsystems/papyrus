// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! User accounts.

use model::{Email, NewUser, OffsetDateTime, Role, User, UserId};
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
    email: String,
    first_name: String,
    last_name: String,
    role: &str,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
    archived_at: Option<OffsetDateTime>,
    avatar_updated_at: Option<OffsetDateTime>,
) -> Result<User, Error> {
    Ok(User {
        id: UserId::from_uuid(id),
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
    })
}

/// Creates a user. Fails with `Conflict` if the e-mail address is taken.
pub async fn create<'e>(
    ex: impl PgExecutor<'e>,
    new: &NewUser,
    password_hash: &str,
) -> Result<User, Error> {
    let id = UserId::new();
    let row = sqlx::query!(
        r#"insert into users (id, email, first_name, last_name, password_hash, role)
           values ($1, $2, $3, $4, $5, $6)
           returning id, email, first_name, last_name, role, created_at, updated_at, archived_at"#,
        id.as_uuid(),
        new.email.as_str(),
        new.name.first,
        new.name.last,
        password_hash,
        new.role.as_str(),
    )
    .fetch_one(ex)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => {
            Error::Conflict("a user with this e-mail address already exists")
        }
        _ => Error::from(e),
    })?;
    to_user(
        row.id,
        row.email,
        row.first_name,
        row.last_name,
        &row.role,
        row.created_at,
        row.updated_at,
        row.archived_at,
        // A new user has no picture yet.
        None,
    )
}

/// Looks up an active (not archived) user and its password hash by e-mail.
pub async fn find_credentials<'e>(
    ex: impl PgExecutor<'e>,
    email: &Email,
) -> Result<Option<Credentials>, Error> {
    let row = sqlx::query!(
        r#"select u.id, u.email, u.first_name, u.last_name, u.role, u.password_hash,
                  u.created_at, u.updated_at, u.archived_at,
                  a.updated_at as "avatar_updated_at?"
           from users u left join user_avatars a on a.user_id = u.id
           where u.email = $1 and u.archived_at is null"#,
        email.as_str(),
    )
    .fetch_optional(ex)
    .await?;
    row.map(|r| {
        Ok(Credentials {
            user: to_user(
                r.id,
                r.email,
                r.first_name,
                r.last_name,
                &r.role,
                r.created_at,
                r.updated_at,
                r.archived_at,
                r.avatar_updated_at,
            )?,
            password_hash: r.password_hash,
        })
    })
    .transpose()
}

/// Fetches a user by id.
pub async fn get<'e>(ex: impl PgExecutor<'e>, id: UserId) -> Result<User, Error> {
    let r = sqlx::query!(
        r#"select u.id, u.email, u.first_name, u.last_name, u.role,
                  u.created_at, u.updated_at, u.archived_at,
                  a.updated_at as "avatar_updated_at?"
           from users u left join user_avatars a on a.user_id = u.id
           where u.id = $1"#,
        id.as_uuid(),
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    to_user(
        r.id,
        r.email,
        r.first_name,
        r.last_name,
        &r.role,
        r.created_at,
        r.updated_at,
        r.archived_at,
        r.avatar_updated_at,
    )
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
    async fn unknown_user_is_not_found(pool: PgPool) {
        assert!(matches!(
            get(&pool, UserId::new()).await,
            Err(Error::NotFound)
        ));
        let email = Email::parse("nobody@example.com").unwrap();
        assert!(find_credentials(&pool, &email).await.unwrap().is_none());
    }
}
