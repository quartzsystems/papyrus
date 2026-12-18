// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The password categories kept on the Admin pages and suggested in every
//! organization. A password's category is free text; these are matched to it
//! by name, without regard to case.

use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::Error;

/// A category still offered, with how many passwords that are not archived
/// have it, across every organization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub id: Uuid,
    pub name: String,
    pub password_count: i64,
}

/// The categories still offered, by name.
pub async fn list<'e>(ex: impl PgExecutor<'e>) -> Result<Vec<Category>, Error> {
    Ok(sqlx::query_as!(
        Category,
        r#"select c.id, c.name,
                  (select count(*) from passwords p
                   where lower(p.category) = lower(c.name) and p.category <> ''
                     and p.archived_at is null) as "password_count!"
           from password_categories c
           where c.archived_at is null
           order by lower(c.name)"#
    )
    .fetch_all(ex)
    .await?)
}

/// The names of the categories still offered, by name: the suggestions.
pub async fn names<'e>(ex: impl PgExecutor<'e>) -> Result<Vec<String>, Error> {
    Ok(sqlx::query_scalar!(
        "select name from password_categories where archived_at is null order by lower(name)"
    )
    .fetch_all(ex)
    .await?)
}

/// A taken name is `Conflict`.
fn name_taken(e: sqlx::Error) -> Error {
    match &e {
        sqlx::Error::Database(d)
            if d.is_unique_violation()
                && d.constraint() == Some("password_categories_name_key") =>
        {
            Error::Conflict("the name is taken")
        }
        _ => Error::from(e),
    }
}

/// Adds a category, with the count of passwords that already have it. `name`
/// must already be checked; a name taken by one still offered is `Conflict`.
pub async fn create(conn: &mut PgConnection, name: &str) -> Result<Category, Error> {
    let id = Uuid::now_v7();
    sqlx::query!(
        "insert into password_categories (id, name) values ($1, $2)",
        id,
        name
    )
    .execute(&mut *conn)
    .await
    .map_err(name_taken)?;
    get(conn, id).await
}

/// A category still offered, with its count. An archived or unknown one is
/// `NotFound`.
pub async fn get<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<Category, Error> {
    sqlx::query_as!(
        Category,
        r#"select c.id, c.name,
                  (select count(*) from passwords p
                   where lower(p.category) = lower(c.name) and p.category <> ''
                     and p.archived_at is null) as "password_count!"
           from password_categories c
           where c.id = $1 and c.archived_at is null"#,
        id
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)
}

/// The name of a category still offered, locked for a change.
async fn name_for_update(conn: &mut PgConnection, id: Uuid) -> Result<String, Error> {
    sqlx::query_scalar!(
        "select name from password_categories where id = $1 and archived_at is null for update",
        id
    )
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(Error::NotFound)
}

/// What a rename changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renamed {
    pub old_name: String,
    /// Passwords, archived ones included, in any organization, that had the
    /// old name and now have the new one.
    pub passwords: u64,
}

/// Renames a category still offered, and every password that has its old
/// name, in any organization. `name` must already be checked. An archived or
/// unknown one is `NotFound`; a name taken by another is `Conflict`.
pub async fn rename(conn: &mut PgConnection, id: Uuid, name: &str) -> Result<Renamed, Error> {
    let old_name = name_for_update(conn, id).await?;
    sqlx::query!(
        "update password_categories set name = $2 where id = $1",
        id,
        name
    )
    .execute(&mut *conn)
    .await
    .map_err(name_taken)?;
    let passwords = sqlx::query!(
        "update passwords set category = $2
         where lower(category) = lower($1) and category <> '' and category <> $2",
        old_name,
        name
    )
    .execute(&mut *conn)
    .await?
    .rows_affected();
    Ok(Renamed {
        old_name,
        passwords,
    })
}

/// Archives a category: it is no longer suggested, and passwords that have it
/// keep it. Returns its name. An archived or unknown one is `NotFound`.
pub async fn archive(conn: &mut PgConnection, id: Uuid) -> Result<String, Error> {
    let name = name_for_update(conn, id).await?;
    sqlx::query!(
        "update password_categories set archived_at = now() where id = $1",
        id
    )
    .execute(&mut *conn)
    .await?;
    Ok(name)
}
