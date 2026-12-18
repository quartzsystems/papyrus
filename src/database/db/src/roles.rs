// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Custom roles. Built-in roles live in code (`model::BuiltInRole`).

use model::{BuiltInRole, CustomRole, PermissionSet, RoleId, RoleInput, UserId};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::Error;

macro_rules! to_role {
    ($r:expr) => {
        PermissionSet::parse(&$r.permissions)
            .map_err(|e| Error::Corrupt(e.to_string()))
            .map(|permissions| CustomRole {
                id: RoleId::from_uuid($r.id),
                short_id: $r.short_id,
                name: $r.name,
                description: $r.description,
                permissions,
                created_at: $r.created_at,
                updated_at: $r.updated_at,
            })
    };
}

/// Maps a unique violation on the name to `Conflict`.
fn name_taken(e: sqlx::Error) -> Error {
    match &e {
        sqlx::Error::Database(d)
            if d.is_unique_violation() && d.constraint() == Some("roles_name_key") =>
        {
            Error::Conflict("a role with this name already exists")
        }
        _ => Error::from(e),
    }
}

/// All custom roles, by name.
pub async fn list<'e>(ex: impl PgExecutor<'e>) -> Result<Vec<CustomRole>, Error> {
    let rows = sqlx::query!(
        "select id, short_id, name, description, permissions, created_at, updated_at
         from roles order by lower(name)"
    )
    .fetch_all(ex)
    .await?;
    rows.into_iter().map(|r| to_role!(r)).collect()
}

pub async fn get<'e>(ex: impl PgExecutor<'e>, id: RoleId) -> Result<CustomRole, Error> {
    let r = sqlx::query!(
        "select id, short_id, name, description, permissions, created_at, updated_at
         from roles where id = $1",
        id.as_uuid()
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    to_role!(r)
}

/// Active users per role: `(role, custom role id, count)`.
pub async fn user_counts<'e>(
    ex: impl PgExecutor<'e>,
) -> Result<Vec<(String, Option<RoleId>, i64)>, Error> {
    let rows = sqlx::query!(
        r#"select role, custom_role_id, count(*) as "count!"
           from users where archived_at is null group by role, custom_role_id"#
    )
    .fetch_all(ex)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.role, r.custom_role_id.map(RoleId::from_uuid), r.count))
        .collect())
}

/// Fails with `Conflict` if another role has the name (ignoring case).
pub async fn create<'e>(ex: impl PgExecutor<'e>, input: &RoleInput) -> Result<CustomRole, Error> {
    let r = sqlx::query!(
        "insert into roles (id, name, description, permissions) values ($1, $2, $3, $4)
         returning id, short_id, name, description, permissions, created_at, updated_at",
        RoleId::new().as_uuid(),
        input.name,
        input.description,
        &input.permissions.names(),
    )
    .fetch_one(ex)
    .await
    .map_err(name_taken)?;
    to_role!(r)
}

/// Fails with `Conflict` if another role has the name (ignoring case).
pub async fn update<'e>(
    ex: impl PgExecutor<'e>,
    id: RoleId,
    input: &RoleInput,
) -> Result<CustomRole, Error> {
    let r = sqlx::query!(
        "update roles set name = $2, description = $3, permissions = $4 where id = $1
         returning id, short_id, name, description, permissions, created_at, updated_at",
        id.as_uuid(),
        input.name,
        input.description,
        &input.permissions.names(),
    )
    .fetch_optional(ex)
    .await
    .map_err(name_taken)?
    .ok_or(Error::NotFound)?;
    to_role!(r)
}

/// Deletes a custom role. Its users, archived ones included, get `replacement`
/// instead; returns the active ones.
pub async fn delete(
    conn: &mut PgConnection,
    id: RoleId,
    replacement: BuiltInRole,
) -> Result<Vec<UserId>, Error> {
    let moved = sqlx::query!(
        r#"update users set role = $2, custom_role_id = null where custom_role_id = $1
           returning id, archived_at is null as "active!""#,
        id.as_uuid(),
        replacement.as_str(),
    )
    .fetch_all(&mut *conn)
    .await?;
    let done = sqlx::query!("delete from roles where id = $1", id.as_uuid())
        .execute(&mut *conn)
        .await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(moved
        .into_iter()
        .filter(|r| r.active)
        .map(|r| UserId::from_uuid(r.id))
        .collect::<Vec<_>>())
}

/// Locks a custom role until the transaction ends; `NotFound` if there is none.
pub async fn lock<'e>(ex: impl PgExecutor<'e>, id: RoleId) -> Result<(), Error> {
    sqlx::query_scalar!(
        "select id from roles where id = $1 for update",
        id.as_uuid()
    )
    .fetch_optional(ex)
    .await?
    .map(|_: Uuid| ())
    .ok_or(Error::NotFound)
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::{NewUser, Role};
    use sqlx::PgPool;

    fn input(name: &str, permissions: &[&str]) -> RoleInput {
        RoleInput::new(name, "", permissions).unwrap()
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn create_update_and_names_are_unique(pool: PgPool) {
        let role = create(&pool, &input("Help desk", &["users.manage"]))
            .await
            .unwrap();
        assert!((100_000_000..1_000_000_000).contains(&role.short_id));
        assert_eq!(role.permissions.names(), ["users.manage"]);
        assert!(matches!(
            create(&pool, &input("HELP DESK", &[])).await,
            Err(Error::Conflict(_))
        ));
        let changed = update(&pool, role.id, &input("Service desk", &["data.import"]))
            .await
            .unwrap();
        assert_eq!(changed.name, "Service desk");
        assert_eq!(list(&pool).await.unwrap(), [changed]);
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn deleting_moves_users_to_the_replacement(pool: PgPool) {
        let role = create(&pool, &input("Help desk", &[])).await.unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let user = crate::users::create(
            &mut conn,
            &NewUser::new("a@example.com", "A", "", Role::Custom(role.id)).unwrap(),
            "h",
        )
        .await
        .unwrap();
        assert_eq!(user.role, Role::Custom(role.id));
        let counts = user_counts(&pool).await.unwrap();
        assert_eq!(counts, [("custom".to_owned(), Some(role.id), 1)]);

        let moved = delete(&mut conn, role.id, BuiltInRole::ReadOnly)
            .await
            .unwrap();
        assert_eq!(moved, [user.id]);
        assert_eq!(
            crate::users::get(&pool, user.id).await.unwrap().role,
            Role::ReadOnly
        );
        assert!(matches!(get(&pool, role.id).await, Err(Error::NotFound)));
    }
}
