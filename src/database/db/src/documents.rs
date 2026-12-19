// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Documents of organizations and their folders.

use model::{OffsetDateTime, OrganizationId, UserId};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::Error;

/// A document, with the names of who made it and who last changed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub id: Uuid,
    pub short_id: i64,
    pub organization_id: OrganizationId,
    pub folder_id: Option<Uuid>,
    pub name: String,
    /// Its owner, while that account exists.
    pub created_by: Option<UserId>,
    pub created_by_name: Option<String>,
    pub created_at: OffsetDateTime,
    /// The last change; `None` until there is one.
    pub updated_at: Option<OffsetDateTime>,
    pub updated_by: Option<UserId>,
    pub updated_by_name: Option<String>,
    pub archived_at: Option<OffsetDateTime>,
}

impl Document {
    pub fn is_archived(&self) -> bool {
        self.archived_at.is_some()
    }
}

/// A folder of documents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub id: Uuid,
    pub organization_id: OrganizationId,
    pub name: String,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

macro_rules! document {
    ($r:expr) => {{
        let r = $r;
        Document {
            id: r.id,
            short_id: r.short_id,
            organization_id: OrganizationId::from_uuid(r.organization_id),
            folder_id: r.folder_id,
            name: r.name,
            created_by: r.created_by.map(UserId::from_uuid),
            created_by_name: r.created_by_name.or(r.created_by_email),
            created_at: r.created_at,
            updated_at: r.updated_at,
            updated_by: r.updated_by.map(UserId::from_uuid),
            updated_by_name: r.updated_by_name.or(r.updated_by_email),
            archived_at: r.archived_at,
        }
    }};
}

/// `organization`'s documents, archived ones included, by name.
pub async fn list<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
) -> Result<Vec<Document>, Error> {
    let rows = sqlx::query!(
        r#"select d.id, d.short_id, d.organization_id, d.folder_id, d.name,
                  d.created_by, d.created_at, d.updated_at, d.updated_by, d.archived_at,
                  nullif(btrim(c.first_name || ' ' || c.last_name), '') as created_by_name,
                  c.email as "created_by_email?",
                  nullif(btrim(u.first_name || ' ' || u.last_name), '') as updated_by_name,
                  u.email as "updated_by_email?"
           from documents d
           left join users c on c.id = d.created_by
           left join users u on u.id = d.updated_by
           where d.organization_id = $1
           order by lower(d.name), d.id"#,
        organization.as_uuid(),
    )
    .fetch_all(ex)
    .await?;
    Ok(rows.into_iter().map(|r| document!(r)).collect())
}

pub async fn get<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<Document, Error> {
    let r = sqlx::query!(
        r#"select d.id, d.short_id, d.organization_id, d.folder_id, d.name,
                  d.created_by, d.created_at, d.updated_at, d.updated_by, d.archived_at,
                  nullif(btrim(c.first_name || ' ' || c.last_name), '') as created_by_name,
                  c.email as "created_by_email?",
                  nullif(btrim(u.first_name || ' ' || u.last_name), '') as updated_by_name,
                  u.email as "updated_by_email?"
           from documents d
           left join users c on c.id = d.created_by
           left join users u on u.id = d.updated_by
           where d.id = $1"#,
        id,
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    Ok(document!(r))
}

/// Locks document `id` for the rest of the transaction.
pub async fn lock(conn: &mut PgConnection, id: Uuid) -> Result<(), Error> {
    sqlx::query_scalar!("select id from documents where id = $1 for update", id)
        .fetch_optional(conn)
        .await?
        .ok_or(Error::NotFound)?;
    Ok(())
}

pub async fn id_for_short_id<'e>(ex: impl PgExecutor<'e>, short_id: i64) -> Result<Uuid, Error> {
    sqlx::query_scalar!("select id from documents where short_id = $1", short_id)
        .fetch_optional(ex)
        .await?
        .ok_or(Error::NotFound)
}

pub async fn organization_of<'e>(
    ex: impl PgExecutor<'e>,
    id: Uuid,
) -> Result<OrganizationId, Error> {
    sqlx::query_scalar!("select organization_id from documents where id = $1", id)
        .fetch_optional(ex)
        .await?
        .map(OrganizationId::from_uuid)
        .ok_or(Error::NotFound)
}

/// How many of `organization`'s documents are not archived.
pub async fn count<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
) -> Result<i64, Error> {
    Ok(sqlx::query_scalar!(
        r#"select count(*) as "count!" from documents
           where organization_id = $1 and archived_at is null"#,
        organization.as_uuid(),
    )
    .fetch_one(ex)
    .await?)
}

/// A new document.
pub struct NewDocument<'a> {
    pub organization: OrganizationId,
    pub folder: Option<Uuid>,
    pub name: &'a str,
    pub created_by: UserId,
}

pub async fn create(conn: &mut PgConnection, new: &NewDocument<'_>) -> Result<Document, Error> {
    if let Some(folder) = new.folder {
        check_folder(&mut *conn, new.organization, folder).await?;
    }
    let id = Uuid::now_v7();
    sqlx::query!(
        "insert into documents (id, organization_id, folder_id, name, created_by)
         values ($1, $2, $3, $4, $5)",
        id,
        new.organization.as_uuid(),
        new.folder,
        new.name,
        new.created_by.as_uuid(),
    )
    .execute(&mut *conn)
    .await?;
    get(&mut *conn, id).await
}

/// Renames a document: a change to it, made by `by`.
pub async fn rename<'e>(
    ex: impl PgExecutor<'e>,
    id: Uuid,
    name: &str,
    by: UserId,
) -> Result<(), Error> {
    sqlx::query!(
        "update documents set name = $2, updated_at = now(), updated_by = $3 where id = $1",
        id,
        name,
        by.as_uuid(),
    )
    .execute(ex)
    .await?;
    Ok(())
}

/// Moves a document into a folder of its organization, or with `None` to the
/// top level. Not a change to the document.
pub async fn set_folder(
    conn: &mut PgConnection,
    id: Uuid,
    organization: OrganizationId,
    folder: Option<Uuid>,
) -> Result<(), Error> {
    if let Some(folder) = folder {
        check_folder(&mut *conn, organization, folder).await?;
    }
    sqlx::query!(
        "update documents set folder_id = $2 where id = $1",
        id,
        folder
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Archives or restores a document.
pub async fn set_archived<'e>(
    ex: impl PgExecutor<'e>,
    id: Uuid,
    archived: bool,
) -> Result<(), Error> {
    sqlx::query!(
        "update documents set archived_at = case when $2 then now() else null end where id = $1",
        id,
        archived,
    )
    .execute(ex)
    .await?;
    Ok(())
}

// Folders.

fn folder_conflict(e: sqlx::Error) -> Error {
    match e {
        sqlx::Error::Database(d)
            if d.is_unique_violation() && d.constraint() == Some("document_folders_name_key") =>
        {
            Error::Conflict("folder_name_taken")
        }
        other => other.into(),
    }
}

/// The folder must exist in `organization`.
async fn check_folder(
    conn: &mut PgConnection,
    organization: OrganizationId,
    folder: Uuid,
) -> Result<(), Error> {
    let found = sqlx::query_scalar!(
        r#"select exists (select 1 from document_folders where id = $1 and organization_id = $2)
           as "found!""#,
        folder,
        organization.as_uuid()
    )
    .fetch_one(conn)
    .await?;
    if found {
        Ok(())
    } else {
        Err(Error::Invalid(
            "there is no such folder in this organization",
        ))
    }
}

/// `organization`'s folders, by name.
pub async fn folders<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
) -> Result<Vec<Folder>, Error> {
    let rows = sqlx::query!(
        "select id, organization_id, name, created_at, updated_at from document_folders
         where organization_id = $1 order by lower(name), id",
        organization.as_uuid()
    )
    .fetch_all(ex)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| Folder {
            id: r.id,
            organization_id: OrganizationId::from_uuid(r.organization_id),
            name: r.name,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
        .collect())
}

pub async fn folder<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<Folder, Error> {
    let r = sqlx::query!(
        "select id, organization_id, name, created_at, updated_at from document_folders
         where id = $1",
        id
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    Ok(Folder {
        id: r.id,
        organization_id: OrganizationId::from_uuid(r.organization_id),
        name: r.name,
        created_at: r.created_at,
        updated_at: r.updated_at,
    })
}

pub async fn create_folder<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
    name: &str,
) -> Result<Folder, Error> {
    let r = sqlx::query!(
        "insert into document_folders (id, organization_id, name) values ($1, $2, $3)
         returning id, organization_id, name, created_at, updated_at",
        Uuid::now_v7(),
        organization.as_uuid(),
        name,
    )
    .fetch_one(ex)
    .await
    .map_err(folder_conflict)?;
    Ok(Folder {
        id: r.id,
        organization_id: OrganizationId::from_uuid(r.organization_id),
        name: r.name,
        created_at: r.created_at,
        updated_at: r.updated_at,
    })
}

/// Deletes a folder; its documents move to the top level.
pub async fn delete_folder<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<(), Error> {
    let done = sqlx::query!("delete from document_folders where id = $1", id)
        .execute(ex)
        .await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

pub async fn rename_folder<'e>(ex: impl PgExecutor<'e>, id: Uuid, name: &str) -> Result<(), Error> {
    let done = sqlx::query!(
        "update document_folders set name = $2 where id = $1",
        id,
        name
    )
    .execute(ex)
    .await
    .map_err(folder_conflict)?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;

    async fn organization(pool: &PgPool, name: &str) -> OrganizationId {
        let new = model::NewOrganization::new(name, None).unwrap();
        let mut tx = pool.begin().await.unwrap();
        let org = crate::organizations::create(&mut tx, &new).await.unwrap();
        tx.commit().await.unwrap();
        org.id
    }

    async fn user(pool: &PgPool, email: &str, first: &str) -> UserId {
        let new = model::NewUser::new(email, first, "Smith", model::Role::Editor).unwrap();
        crate::users::create(&mut pool.acquire().await.unwrap(), &new, "hash")
            .await
            .unwrap()
            .id
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn documents_and_folders(pool: PgPool) {
        let org = organization(&pool, "Acme").await;
        let other = organization(&pool, "Other").await;
        let ann = user(&pool, "ann@example.com", "Ann").await;
        let bob = user(&pool, "bob@example.com", "Bob").await;
        let mut conn = pool.acquire().await.unwrap();

        let folder = create_folder(&mut *conn, org, "Network").await.unwrap();
        assert!(matches!(
            create_folder(&mut *conn, org, "network").await,
            Err(Error::Conflict("folder_name_taken"))
        ));
        // Names are only unique within an organization.
        let theirs = create_folder(&mut *conn, other, "Network").await.unwrap();

        let doc = create(
            &mut conn,
            &NewDocument {
                organization: org,
                folder: Some(folder.id),
                name: "Runbook",
                created_by: ann,
            },
        )
        .await
        .unwrap();
        assert_eq!(doc.folder_id, Some(folder.id));
        assert_eq!(doc.created_by_name.as_deref(), Some("Ann Smith"));
        assert_eq!(doc.updated_at, None);
        assert_eq!(doc.updated_by, None);
        assert_eq!(
            id_for_short_id(&mut *conn, doc.short_id).await.unwrap(),
            doc.id
        );
        assert_eq!(organization_of(&mut *conn, doc.id).await.unwrap(), org);

        // Moving and archiving are not changes to the document.
        set_folder(&mut conn, doc.id, org, None).await.unwrap();
        set_archived(&mut *conn, doc.id, true).await.unwrap();
        let moved = get(&mut *conn, doc.id).await.unwrap();
        assert_eq!(moved.folder_id, None);
        assert!(moved.is_archived());
        assert_eq!(moved.updated_at, None);
        assert_eq!(count(&mut *conn, org).await.unwrap(), 0);
        set_archived(&mut *conn, doc.id, false).await.unwrap();
        assert_eq!(count(&mut *conn, org).await.unwrap(), 1);

        // Renaming is, by whoever did it.
        rename(&mut *conn, doc.id, "Run book", bob).await.unwrap();
        let renamed = get(&mut *conn, doc.id).await.unwrap();
        assert_eq!(renamed.name, "Run book");
        assert!(renamed.updated_at.is_some());
        assert_eq!(renamed.updated_by, Some(bob));
        assert_eq!(renamed.updated_by_name.as_deref(), Some("Bob Smith"));
        assert_eq!(renamed.created_by, Some(ann));

        // A folder of another organization is refused.
        assert!(matches!(
            set_folder(&mut conn, doc.id, org, Some(theirs.id)).await,
            Err(Error::Invalid(_))
        ));

        // Deleting a folder moves its documents out.
        set_folder(&mut conn, doc.id, org, Some(folder.id))
            .await
            .unwrap();
        rename_folder(&mut *conn, folder.id, "Servers")
            .await
            .unwrap();
        assert_eq!(folders(&mut *conn, org).await.unwrap()[0].name, "Servers");
        delete_folder(&mut *conn, folder.id).await.unwrap();
        assert_eq!(get(&mut *conn, doc.id).await.unwrap().folder_id, None);
        assert!(matches!(
            delete_folder(&mut *conn, folder.id).await,
            Err(Error::NotFound)
        ));
        assert_eq!(list(&mut *conn, org).await.unwrap().len(), 1);
        assert!(list(&mut *conn, other).await.unwrap().is_empty());
    }
}
