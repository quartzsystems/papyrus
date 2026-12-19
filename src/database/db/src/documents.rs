// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Documents of organizations and their folders.

use model::{GroupId, OffsetDateTime, OrganizationId, PasswordAccess, UserId};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::{Error, passwords::Viewer};

/// A document, with the names of who made it and who last changed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub id: Uuid,
    pub short_id: i64,
    pub organization_id: OrganizationId,
    pub folder_id: Option<Uuid>,
    /// `document`, `canvas` or `file`.
    pub kind: String,
    pub name: String,
    /// The uploaded file a `file` document is.
    pub file: Option<File>,
    /// Its status, from the Admin list, while it has one.
    pub status: Option<Status>,
    /// Its owner, while that account exists.
    pub created_by: Option<UserId>,
    pub created_by_name: Option<String>,
    pub created_at: OffsetDateTime,
    /// The last change; `None` until there is one.
    pub updated_at: Option<OffsetDateTime>,
    pub updated_by: Option<UserId>,
    pub updated_by_name: Option<String>,
    pub archived_at: Option<OffsetDateTime>,
    /// Who may see it, on top of access to its organization.
    pub access: PasswordAccess,
    /// When its text was last published; `None` until it is.
    pub published_at: Option<OffsetDateTime>,
    /// Whether a draft not yet published is being edited.
    pub has_draft: bool,
}

impl Document {
    pub fn is_archived(&self) -> bool {
        self.archived_at.is_some()
    }
}

/// A document's status: what the list shows of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub id: Uuid,
    pub name: String,
    pub color: String,
}

/// The file a document is: what the page shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub id: Uuid,
    /// `pdf` or `text`.
    pub file_type: String,
    /// The name it was uploaded with.
    pub name: String,
    pub size: i64,
}

/// A folder of documents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub id: Uuid,
    /// A shorter id for addresses, such as `?folder=123456789`.
    pub short_id: i64,
    pub organization_id: OrganizationId,
    /// The folder it is in; `None` at the top level.
    pub parent_id: Option<Uuid>,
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
            kind: r.kind,
            name: r.name,
            file: match (r.file_id, r.file_type, r.file_name, r.file_size) {
                (Some(id), Some(file_type), Some(name), Some(size)) => Some(File {
                    id,
                    file_type,
                    name,
                    size,
                }),
                _ => None,
            },
            status: match (r.status_id, r.status_name, r.status_color) {
                (Some(id), Some(name), Some(color)) => Some(Status { id, name, color }),
                _ => None,
            },
            created_by: r.created_by.map(UserId::from_uuid),
            created_by_name: r.created_by_name.or(r.created_by_email),
            created_at: r.created_at,
            updated_at: r.updated_at,
            updated_by: r.updated_by.map(UserId::from_uuid),
            updated_by_name: r.updated_by_name.or(r.updated_by_email),
            archived_at: r.archived_at,
            access: PasswordAccess::parse(&r.access).unwrap_or(PasswordAccess::Private),
            published_at: r.published_at,
            has_draft: r.has_draft,
        }
    }};
}

/// `organization`'s documents that `viewer` may see, archived ones included,
/// by name.
pub async fn list<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
    viewer: Viewer,
) -> Result<Vec<Document>, Error> {
    let rows = sqlx::query!(
        r#"select d.id, d.short_id, d.organization_id, d.folder_id, d.kind, d.name,
                  d.created_by, d.created_at, d.updated_at, d.updated_by, d.archived_at,
                  nullif(btrim(c.first_name || ' ' || c.last_name), '') as created_by_name,
                  c.email as "created_by_email?",
                  nullif(btrim(u.first_name || ' ' || u.last_name), '') as updated_by_name,
                  u.email as "updated_by_email?",
                  d.status_id, s.name as "status_name?", s.color as "status_color?",
                  f.id as "file_id?", f.file_type as "file_type?", f.name as "file_name?",
                  f.size as "file_size?",
                  d.access, d.published_at, d.draft is not null as "has_draft!"
           from documents d
           left join users c on c.id = d.created_by
           left join users u on u.id = d.updated_by
           left join document_statuses s on s.id = d.status_id
           left join document_files f on f.document_id = d.id
           where d.organization_id = $1 and document_visible(d, $2, $3)
           order by lower(d.name), d.id"#,
        organization.as_uuid(),
        viewer.user.as_uuid(),
        viewer.admin,
    )
    .fetch_all(ex)
    .await?;
    Ok(rows.into_iter().map(|r| document!(r)).collect())
}

pub async fn get<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<Document, Error> {
    let r = sqlx::query!(
        r#"select d.id, d.short_id, d.organization_id, d.folder_id, d.kind, d.name,
                  d.created_by, d.created_at, d.updated_at, d.updated_by, d.archived_at,
                  nullif(btrim(c.first_name || ' ' || c.last_name), '') as created_by_name,
                  c.email as "created_by_email?",
                  nullif(btrim(u.first_name || ' ' || u.last_name), '') as updated_by_name,
                  u.email as "updated_by_email?",
                  d.status_id, s.name as "status_name?", s.color as "status_color?",
                  f.id as "file_id?", f.file_type as "file_type?", f.name as "file_name?",
                  f.size as "file_size?",
                  d.access, d.published_at, d.draft is not null as "has_draft!"
           from documents d
           left join users c on c.id = d.created_by
           left join users u on u.id = d.updated_by
           left join document_statuses s on s.id = d.status_id
           left join document_files f on f.document_id = d.id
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
    /// A status still offered.
    pub status: Option<Uuid>,
    /// `document`, `canvas` or `file`; a file is added with [`add_file`].
    pub kind: &'a str,
    pub name: &'a str,
    pub created_by: UserId,
}

pub async fn create(conn: &mut PgConnection, new: &NewDocument<'_>) -> Result<Document, Error> {
    if let Some(folder) = new.folder {
        check_folder(&mut *conn, new.organization, folder).await?;
    }
    if let Some(status) = new.status {
        crate::document_statuses::check_offered(&mut *conn, status).await?;
    }
    let id = Uuid::now_v7();
    sqlx::query!(
        "insert into documents (id, organization_id, folder_id, status_id, kind, name, created_by)
         values ($1, $2, $3, $4, $5, $6, $7)",
        id,
        new.organization.as_uuid(),
        new.folder,
        new.status,
        new.kind,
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

/// Sets or clears a document's status: a change to it, made by `by`. A new
/// status must be one still offered.
pub async fn set_status(
    conn: &mut PgConnection,
    id: Uuid,
    status: Option<Uuid>,
    by: UserId,
) -> Result<(), Error> {
    if let Some(status) = status {
        crate::document_statuses::check_offered(&mut *conn, status).await?;
    }
    sqlx::query!(
        "update documents set status_id = $2, updated_at = now(), updated_by = $3 where id = $1",
        id,
        status,
        by.as_uuid(),
    )
    .execute(&mut *conn)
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

// Text, drafts and revisions.

/// What a written document says: its published text and the draft being
/// edited, if there is one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Content {
    /// The published text, in Markdown; empty until something is published.
    pub content: String,
    pub published_at: Option<OffsetDateTime>,
    pub published_by: Option<UserId>,
    pub published_by_name: Option<String>,
    /// The number of the last revision; `None` until the first publish.
    pub version: Option<i32>,
    pub draft: Option<String>,
    pub draft_saved_at: Option<OffsetDateTime>,
    pub draft_saved_by: Option<UserId>,
    pub draft_saved_by_name: Option<String>,
}

pub async fn content<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<Content, Error> {
    let r = sqlx::query!(
        r#"select d.content, d.published_at, d.published_by, d.draft, d.draft_saved_at,
                  d.draft_saved_by,
                  coalesce(nullif(btrim(p.first_name || ' ' || p.last_name), ''), p.email)
                      as published_by_name,
                  coalesce(nullif(btrim(s.first_name || ' ' || s.last_name), ''), s.email)
                      as draft_saved_by_name,
                  (select max(version) from document_revisions r where r.document_id = d.id)
                      as version
           from documents d
           left join users p on p.id = d.published_by
           left join users s on s.id = d.draft_saved_by
           where d.id = $1"#,
        id,
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    Ok(Content {
        content: r.content,
        published_at: r.published_at,
        published_by: r.published_by.map(UserId::from_uuid),
        published_by_name: r.published_by_name,
        version: r.version,
        draft: r.draft,
        draft_saved_at: r.draft_saved_at,
        draft_saved_by: r.draft_saved_by.map(UserId::from_uuid),
        draft_saved_by_name: r.draft_saved_by_name,
    })
}

/// Keeps `text` as the document's draft. Not a change to the document until
/// it is published.
pub async fn save_draft<'e>(
    ex: impl PgExecutor<'e>,
    id: Uuid,
    text: &str,
    by: UserId,
) -> Result<(), Error> {
    sqlx::query!(
        "update documents set draft = $2, draft_saved_at = clock_timestamp(), draft_saved_by = $3
         where id = $1",
        id,
        text,
        by.as_uuid(),
    )
    .execute(ex)
    .await?;
    Ok(())
}

/// Throws the draft away; the published text stays.
pub async fn discard_draft<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<(), Error> {
    sqlx::query!(
        "update documents set draft = null, draft_saved_at = null, draft_saved_by = null
         where id = $1",
        id,
    )
    .execute(ex)
    .await?;
    Ok(())
}

/// Publishes the draft, or the text as it is when there is none: it becomes
/// what readers see and a new revision. A change to the document, made by
/// `by`. Returns the revision's number. The caller locks the document.
pub async fn publish(conn: &mut PgConnection, id: Uuid, by: UserId) -> Result<i32, Error> {
    let r = sqlx::query!(
        r#"update documents
           set content = coalesce(draft, content), draft = null, draft_saved_at = null,
               draft_saved_by = null, published_at = now(), published_by = $2,
               updated_at = now(), updated_by = $2
           where id = $1
           returning name, content"#,
        id,
        by.as_uuid(),
    )
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(Error::NotFound)?;
    let version = sqlx::query_scalar!(
        r#"insert into document_revisions (id, document_id, version, name, content, created_by)
           select $1, $2, coalesce(max(version), 0) + 1, $3, $4, $5
           from document_revisions where document_id = $2
           returning version"#,
        Uuid::now_v7(),
        id,
        r.name,
        r.content,
        by.as_uuid(),
    )
    .fetch_one(&mut *conn)
    .await?;
    Ok(version)
}

/// A published version of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revision {
    pub version: i32,
    /// The document's name when it was published.
    pub name: String,
    pub created_at: OffsetDateTime,
    pub created_by: Option<UserId>,
    pub created_by_name: Option<String>,
    /// Its text; empty in [`revisions`].
    pub content: String,
}

/// A document's revisions, newest first, without their text.
pub async fn revisions<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<Vec<Revision>, Error> {
    let rows = sqlx::query!(
        r#"select r.version, r.name, r.created_at, r.created_by,
                  coalesce(nullif(btrim(u.first_name || ' ' || u.last_name), ''), u.email)
                      as created_by_name
           from document_revisions r
           left join users u on u.id = r.created_by
           where r.document_id = $1
           order by r.version desc"#,
        id,
    )
    .fetch_all(ex)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| Revision {
            version: r.version,
            name: r.name,
            created_at: r.created_at,
            created_by: r.created_by.map(UserId::from_uuid),
            created_by_name: r.created_by_name,
            content: String::new(),
        })
        .collect())
}

/// Revision `version` of a document, with its text.
pub async fn revision<'e>(
    ex: impl PgExecutor<'e>,
    id: Uuid,
    version: i32,
) -> Result<Revision, Error> {
    let r = sqlx::query!(
        r#"select r.version, r.name, r.created_at, r.created_by, r.content,
                  coalesce(nullif(btrim(u.first_name || ' ' || u.last_name), ''), u.email)
                      as created_by_name
           from document_revisions r
           left join users u on u.id = r.created_by
           where r.document_id = $1 and r.version = $2"#,
        id,
        version,
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    Ok(Revision {
        version: r.version,
        name: r.name,
        created_at: r.created_at,
        created_by: r.created_by.map(UserId::from_uuid),
        created_by_name: r.created_by_name,
        content: r.content,
    })
}

// Who may see a document.

/// Whether `viewer` may see document `id`, beside access to its organization.
pub async fn visible<'e>(ex: impl PgExecutor<'e>, id: Uuid, viewer: Viewer) -> Result<bool, Error> {
    Ok(sqlx::query_scalar!(
        r#"select document_visible(d, $2, $3) as "visible!" from documents d where d.id = $1"#,
        id,
        viewer.user.as_uuid(),
        viewer.admin,
    )
    .fetch_optional(ex)
    .await?
    .unwrap_or(false))
}

/// The users and groups a `specific` document names.
pub async fn access_lists(
    conn: &mut PgConnection,
    id: Uuid,
) -> Result<(Vec<UserId>, Vec<GroupId>), Error> {
    let users = sqlx::query_scalar!(
        "select user_id from document_access_users where document_id = $1 order by user_id",
        id
    )
    .fetch_all(&mut *conn)
    .await?;
    let groups = sqlx::query_scalar!(
        "select group_id from document_access_groups where document_id = $1 order by group_id",
        id
    )
    .fetch_all(&mut *conn)
    .await?;
    Ok((
        users.into_iter().map(UserId::from_uuid).collect(),
        groups.into_iter().map(GroupId::from_uuid).collect(),
    ))
}

/// Sets who may see a document. The lists are kept only for `specific`. Not a
/// change to the document.
pub async fn set_access(
    conn: &mut PgConnection,
    id: Uuid,
    access: PasswordAccess,
    users: &[UserId],
    groups: &[GroupId],
) -> Result<(), Error> {
    sqlx::query!(
        "update documents set access = $2 where id = $1",
        id,
        access.as_str()
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "delete from document_access_users where document_id = $1",
        id
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "delete from document_access_groups where document_id = $1",
        id
    )
    .execute(&mut *conn)
    .await?;
    if access != PasswordAccess::Specific {
        return Ok(());
    }
    let users: Vec<Uuid> = users.iter().map(UserId::as_uuid).collect();
    let groups: Vec<Uuid> = groups.iter().map(GroupId::as_uuid).collect();
    sqlx::query!(
        "insert into document_access_users (document_id, user_id)
         select $1, u.id from users u where u.id = any($2) and u.archived_at is null",
        id,
        &users,
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "insert into document_access_groups (document_id, group_id)
         select $1, g.id from groups g where g.id = any($2)",
        id,
        &groups,
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

// Embedded passwords.

/// The passwords shown in a document, in the order they were added. The
/// caller keeps those the reader may see.
pub async fn embedded_passwords<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<Vec<Uuid>, Error> {
    Ok(sqlx::query_scalar!(
        "select password_id from document_passwords where document_id = $1
         order by created_at, password_id",
        id
    )
    .fetch_all(ex)
    .await?)
}

/// Shows `password` in the document. Both must be of one organization, which
/// the caller checks.
pub async fn embed_password<'e>(
    ex: impl PgExecutor<'e>,
    id: Uuid,
    password: Uuid,
    by: UserId,
) -> Result<(), Error> {
    let added = sqlx::query!(
        "insert into document_passwords (document_id, password_id, created_by)
         values ($1, $2, $3) on conflict do nothing",
        id,
        password,
        by.as_uuid(),
    )
    .execute(ex)
    .await?;
    if added.rows_affected() == 0 {
        return Err(Error::Conflict("already_embedded"));
    }
    Ok(())
}

/// Stops showing `password` in the document; the password stays.
pub async fn remove_password<'e>(
    ex: impl PgExecutor<'e>,
    id: Uuid,
    password: Uuid,
) -> Result<(), Error> {
    let removed = sqlx::query!(
        "delete from document_passwords where document_id = $1 and password_id = $2",
        id,
        password,
    )
    .execute(ex)
    .await?;
    if removed.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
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

/// `organization`'s folders, at every level, by name.
pub async fn folders<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
) -> Result<Vec<Folder>, Error> {
    let rows = sqlx::query!(
        "select id, short_id, organization_id, parent_id, name, created_at, updated_at from document_folders
         where organization_id = $1 order by lower(name), id",
        organization.as_uuid()
    )
    .fetch_all(ex)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| Folder {
            id: r.id,
            short_id: r.short_id,
            organization_id: OrganizationId::from_uuid(r.organization_id),
            parent_id: r.parent_id,
            name: r.name,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
        .collect())
}

pub async fn folder<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<Folder, Error> {
    let r = sqlx::query!(
        "select id, short_id, organization_id, parent_id, name, created_at, updated_at from document_folders
         where id = $1",
        id
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    Ok(Folder {
        id: r.id,
        short_id: r.short_id,
        organization_id: OrganizationId::from_uuid(r.organization_id),
        parent_id: r.parent_id,
        name: r.name,
        created_at: r.created_at,
        updated_at: r.updated_at,
    })
}

/// Adds a folder to `organization`, inside `parent` or at the top level.
pub async fn create_folder(
    conn: &mut PgConnection,
    organization: OrganizationId,
    parent: Option<Uuid>,
    name: &str,
) -> Result<Folder, Error> {
    if let Some(parent) = parent {
        check_folder(&mut *conn, organization, parent).await?;
    }
    let id = Uuid::now_v7();
    sqlx::query!(
        "insert into document_folders (id, organization_id, parent_id, name) values ($1, $2, $3, $4)",
        id,
        organization.as_uuid(),
        parent,
        name,
    )
    .execute(&mut *conn)
    .await
    .map_err(folder_conflict)?;
    folder(&mut *conn, id).await
}

/// Moves folder `id` of `organization` into `parent`, or with `None` to the
/// top level. A folder cannot go inside itself or a folder inside it.
pub async fn move_folder(
    conn: &mut PgConnection,
    id: Uuid,
    organization: OrganizationId,
    parent: Option<Uuid>,
) -> Result<(), Error> {
    if let Some(parent) = parent {
        check_folder(&mut *conn, organization, parent).await?;
        // `parent` and the folders above it: `id` must not be one of them.
        let inside = sqlx::query_scalar!(
            r#"with recursive above as (
                   select id, parent_id from document_folders where id = $1
                   union all
                   select f.id, f.parent_id from document_folders f join above a on f.id = a.parent_id
               )
               select exists (select 1 from above where id = $2) as "inside!""#,
            parent,
            id
        )
        .fetch_one(&mut *conn)
        .await?;
        if inside {
            return Err(Error::Invalid(
                "a folder cannot go inside itself or a folder inside it",
            ));
        }
    }
    let done = sqlx::query!(
        "update document_folders set parent_id = $2 where id = $1",
        id,
        parent
    )
    .execute(&mut *conn)
    .await
    .map_err(folder_conflict)?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

/// Deletes a folder. What it holds, folders and documents alike, moves up one
/// level, into its parent; a folder inside it named like one already there is
/// `Conflict("folder_name_taken")`, and nothing changes.
pub async fn delete_folder(conn: &mut PgConnection, id: Uuid) -> Result<(), Error> {
    let parent = folder(&mut *conn, id).await?.parent_id;
    sqlx::query!(
        "update document_folders set parent_id = $2 where parent_id = $1",
        id,
        parent
    )
    .execute(&mut *conn)
    .await
    .map_err(folder_conflict)?;
    sqlx::query!(
        "update documents set folder_id = $2 where folder_id = $1",
        id,
        parent
    )
    .execute(&mut *conn)
    .await?;
    let done = sqlx::query!("delete from document_folders where id = $1", id)
        .execute(&mut *conn)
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

/// The associated data a document file's key is wrapped with.
pub fn file_key_aad(id: Uuid) -> Vec<u8> {
    let mut v = b"document-file:".to_vec();
    v.extend_from_slice(id.as_bytes());
    v
}

/// The file a `file` document is, once its contents are stored.
pub struct NewFile<'a> {
    pub id: Uuid,
    pub document: Uuid,
    /// `pdf` or `text`.
    pub file_type: &'a str,
    pub name: &'a str,
    pub size: i64,
    pub wrapped_key: &'a [u8],
}

pub async fn add_file<'e>(ex: impl PgExecutor<'e>, new: &NewFile<'_>) -> Result<(), Error> {
    sqlx::query!(
        "insert into document_files (id, document_id, file_type, name, size, wrapped_key)
         values ($1, $2, $3, $4, $5, $6)",
        new.id,
        new.document,
        new.file_type,
        new.name,
        new.size,
        new.wrapped_key,
    )
    .execute(ex)
    .await?;
    Ok(())
}

/// The wrapped key of a document's file.
pub async fn file_key<'e>(ex: impl PgExecutor<'e>, file: Uuid) -> Result<Vec<u8>, Error> {
    sqlx::query_scalar!("select wrapped_key from document_files where id = $1", file)
        .fetch_optional(ex)
        .await?
        .ok_or(Error::NotFound)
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

        let folder = create_folder(&mut conn, org, None, "Network")
            .await
            .unwrap();
        assert!(matches!(
            create_folder(&mut conn, org, None, "network").await,
            Err(Error::Conflict("folder_name_taken"))
        ));
        // Names are only unique within an organization.
        let theirs = create_folder(&mut conn, other, None, "Network")
            .await
            .unwrap();

        let doc = create(
            &mut conn,
            &NewDocument {
                organization: org,
                folder: Some(folder.id),
                status: None,
                kind: "document",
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
        delete_folder(&mut conn, folder.id).await.unwrap();
        assert_eq!(get(&mut *conn, doc.id).await.unwrap().folder_id, None);
        assert!(matches!(
            delete_folder(&mut conn, folder.id).await,
            Err(Error::NotFound)
        ));
        let viewer = Viewer {
            user: bob,
            admin: false,
        };
        assert_eq!(list(&mut *conn, org, viewer).await.unwrap().len(), 1);
        assert!(list(&mut *conn, other, viewer).await.unwrap().is_empty());
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn folders_nest_and_deleting_one_moves_its_contents_up(pool: PgPool) {
        let org = organization(&pool, "Acme").await;
        let other = organization(&pool, "Other").await;
        let ann = user(&pool, "ann@example.com", "Ann").await;
        let mut conn = pool.acquire().await.unwrap();

        let network = create_folder(&mut conn, org, None, "Network")
            .await
            .unwrap();
        let vpns = create_folder(&mut conn, org, Some(network.id), "VPNs")
            .await
            .unwrap();
        let site = create_folder(&mut conn, org, Some(vpns.id), "Site A")
            .await
            .unwrap();
        assert_eq!(vpns.parent_id, Some(network.id));
        // Names are unique among siblings only.
        create_folder(&mut conn, org, None, "VPNs").await.unwrap();
        assert!(matches!(
            create_folder(&mut conn, org, Some(network.id), "vpns").await,
            Err(Error::Conflict("folder_name_taken"))
        ));
        let theirs = create_folder(&mut conn, other, None, "X").await.unwrap();
        assert!(matches!(
            create_folder(&mut conn, org, Some(theirs.id), "Y").await,
            Err(Error::Invalid(_))
        ));

        // Not into itself, nor into a folder inside it.
        for target in [network.id, vpns.id, site.id] {
            assert!(matches!(
                move_folder(&mut conn, network.id, org, Some(target)).await,
                Err(Error::Invalid(_))
            ));
        }
        move_folder(&mut conn, site.id, org, None).await.unwrap();
        move_folder(&mut conn, site.id, org, Some(network.id))
            .await
            .unwrap();
        assert_eq!(
            folder(&mut *conn, site.id).await.unwrap().parent_id,
            Some(network.id)
        );

        // Deleting VPNs moves its document up into Network.
        let doc = create(
            &mut conn,
            &NewDocument {
                organization: org,
                folder: Some(vpns.id),
                status: None,
                kind: "document",
                name: "Tunnels",
                created_by: ann,
            },
        )
        .await
        .unwrap();
        delete_folder(&mut conn, vpns.id).await.unwrap();
        assert_eq!(
            get(&mut *conn, doc.id).await.unwrap().folder_id,
            Some(network.id)
        );

        // Deleting Network would move a "VPNs" inside it next to the top-level
        // one: refused until one is renamed.
        let clash = create_folder(&mut conn, org, Some(network.id), "VPNs")
            .await
            .unwrap();
        assert!(matches!(
            delete_folder(&mut conn, network.id).await,
            Err(Error::Conflict("folder_name_taken"))
        ));
        rename_folder(&mut *conn, clash.id, "Tunnels")
            .await
            .unwrap();
        delete_folder(&mut conn, network.id).await.unwrap();
        assert_eq!(folder(&mut *conn, site.id).await.unwrap().parent_id, None);
        assert_eq!(get(&mut *conn, doc.id).await.unwrap().folder_id, None);
    }
}
