// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The document statuses kept on the Admin pages, each with the color of the
//! dot shown beside documents that have it.

use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::Error;

/// A status still offered, with how many documents that are not archived
/// have it, across every organization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub id: Uuid,
    pub name: String,
    pub color: String,
    pub document_count: i64,
}

/// The statuses still offered, by name.
pub async fn list<'e>(ex: impl PgExecutor<'e>) -> Result<Vec<Status>, Error> {
    Ok(sqlx::query_as!(
        Status,
        r#"select s.id, s.name, s.color,
                  (select count(*) from documents d
                   where d.status_id = s.id and d.archived_at is null) as "document_count!"
           from document_statuses s
           where s.archived_at is null
           order by lower(s.name)"#
    )
    .fetch_all(ex)
    .await?)
}

/// A status still offered, with its count. An archived or unknown one is
/// `NotFound`.
pub async fn get<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<Status, Error> {
    sqlx::query_as!(
        Status,
        r#"select s.id, s.name, s.color,
                  (select count(*) from documents d
                   where d.status_id = s.id and d.archived_at is null) as "document_count!"
           from document_statuses s
           where s.id = $1 and s.archived_at is null"#,
        id
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)
}

/// A document's new status must be one still offered.
pub(crate) async fn check_offered(conn: &mut PgConnection, id: Uuid) -> Result<(), Error> {
    let offered = sqlx::query_scalar!(
        r#"select exists (select 1 from document_statuses where id = $1 and archived_at is null)
           as "offered!""#,
        id
    )
    .fetch_one(conn)
    .await?;
    if offered {
        Ok(())
    } else {
        Err(Error::Invalid("there is no such document status"))
    }
}

/// A taken name is `Conflict`.
fn name_taken(e: sqlx::Error) -> Error {
    match &e {
        sqlx::Error::Database(d)
            if d.is_unique_violation() && d.constraint() == Some("document_statuses_name_key") =>
        {
            Error::Conflict("the name is taken")
        }
        _ => Error::from(e),
    }
}

/// Adds a status. `name` and `color` must already be checked; a name taken by
/// one still offered is `Conflict`.
pub async fn create(conn: &mut PgConnection, name: &str, color: &str) -> Result<Status, Error> {
    let id = Uuid::now_v7();
    sqlx::query!(
        "insert into document_statuses (id, name, color) values ($1, $2, $3)",
        id,
        name,
        color
    )
    .execute(&mut *conn)
    .await
    .map_err(name_taken)?;
    get(conn, id).await
}

/// Renames a status still offered, or changes its color. Returns it as it
/// was. An archived or unknown one is `NotFound`; a name taken by another is
/// `Conflict`.
pub async fn update(
    conn: &mut PgConnection,
    id: Uuid,
    name: &str,
    color: &str,
) -> Result<Status, Error> {
    let before = sqlx::query_as!(
        Status,
        r#"select id, name, color, 0::bigint as "document_count!" from document_statuses
           where id = $1 and archived_at is null for update"#,
        id
    )
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(Error::NotFound)?;
    sqlx::query!(
        "update document_statuses set name = $2, color = $3 where id = $1",
        id,
        name,
        color
    )
    .execute(&mut *conn)
    .await
    .map_err(name_taken)?;
    Ok(before)
}

/// Archives a status: it is no longer offered, and documents that have it
/// keep it. Returns its name. An archived or unknown one is `NotFound`.
pub async fn archive(conn: &mut PgConnection, id: Uuid) -> Result<String, Error> {
    let name = sqlx::query_scalar!(
        "update document_statuses set archived_at = now()
         where id = $1 and archived_at is null returning name",
        id
    )
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(Error::NotFound)?;
    Ok(name)
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn the_defaults_and_changing_them(pool: PgPool) {
        let mut conn = pool.acquire().await.unwrap();
        let names: Vec<(String, String)> = list(&mut *conn)
            .await
            .unwrap()
            .into_iter()
            .map(|s| (s.name, s.color))
            .collect();
        assert_eq!(
            names,
            [
                ("Complete".into(), "green".into()),
                ("Draft".into(), "gray".into()),
                ("Needs Revision".into(), "orange".into()),
                ("Unverified".into(), "yellow".into()),
            ]
        );
        let review = create(&mut conn, "Audit Required", "violet").await.unwrap();
        assert!(matches!(
            create(&mut conn, "audit required", "red").await,
            Err(Error::Conflict(_))
        ));
        let before = update(&mut conn, review.id, "Audit Due", "red")
            .await
            .unwrap();
        assert_eq!(before.name, "Audit Required");
        assert_eq!(get(&mut *conn, review.id).await.unwrap().color, "red");
        assert_eq!(archive(&mut conn, review.id).await.unwrap(), "Audit Due");
        assert!(matches!(
            get(&mut *conn, review.id).await,
            Err(Error::NotFound)
        ));
        assert!(matches!(
            check_offered(&mut conn, review.id).await,
            Err(Error::Invalid(_))
        ));
        // Its name is free again.
        create(&mut conn, "Audit Due", "red").await.unwrap();
    }
}
