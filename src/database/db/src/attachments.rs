// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Files attached to items. Rows hold what a file is and its key, wrapped by
//! the organization's data key with [`key_aad`]; the sealed contents are on
//! disk, kept by the API's attachment store under the attachment's id.

use model::{OffsetDateTime, OrganizationId, UserId};
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::{Error, related_items::ItemRef};

/// The associated data an attachment's key is wrapped with.
pub fn key_aad(id: Uuid) -> Vec<u8> {
    let mut v = b"attachment:".to_vec();
    v.extend_from_slice(id.as_bytes());
    v
}

/// A file attached to an item.
#[derive(Debug, Clone)]
pub struct Attachment {
    pub id: Uuid,
    pub organization_id: OrganizationId,
    pub item: ItemRef,
    pub name: String,
    /// Bytes, before sealing.
    pub size: i64,
    /// What the browser said it was; only informative.
    pub content_type: String,
    pub created_by: Option<UserId>,
    pub created_by_name: Option<String>,
    pub created_at: OffsetDateTime,
}

/// A new attachment, its contents already stored.
pub struct NewAttachment<'a> {
    pub id: Uuid,
    pub organization: OrganizationId,
    pub item: ItemRef,
    pub name: &'a str,
    pub size: i64,
    pub content_type: &'a str,
    pub wrapped_key: &'a [u8],
    pub created_by: UserId,
}

macro_rules! attachment {
    ($r:expr) => {{
        let r = $r;
        Attachment {
            id: r.id,
            organization_id: OrganizationId::from_uuid(r.organization_id),
            item: ItemRef {
                kind: model::ItemType::parse(&r.item_type).ok_or_else(|| {
                    Error::Corrupt(format!("unknown item type {:?}", r.item_type))
                })?,
                id: r.item_id,
            },
            name: r.name,
            size: r.size,
            content_type: r.content_type,
            created_by: r.created_by.map(UserId::from_uuid),
            created_by_name: r.by_name.or(r.by_email),
            created_at: r.created_at,
        }
    }};
}

pub async fn create<'e>(ex: impl PgExecutor<'e>, new: &NewAttachment<'_>) -> Result<(), Error> {
    sqlx::query!(
        "insert into attachments (id, organization_id, item_type, item_id, name, size,
                                  content_type, wrapped_key, created_by)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        new.id,
        new.organization.as_uuid(),
        new.item.kind.as_str(),
        new.item.id,
        new.name,
        new.size,
        new.content_type,
        new.wrapped_key,
        new.created_by.as_uuid(),
    )
    .execute(ex)
    .await?;
    Ok(())
}

/// `item`'s attachments, oldest first.
pub async fn of<'e>(ex: impl PgExecutor<'e>, item: ItemRef) -> Result<Vec<Attachment>, Error> {
    let rows = sqlx::query!(
        r#"select a.id, a.organization_id, a.item_type, a.item_id, a.name, a.size,
                  a.content_type, a.created_by, a.created_at,
                  nullif(btrim(u.first_name || ' ' || u.last_name), '') as by_name,
                  u.email as "by_email?"
           from attachments a left join users u on u.id = a.created_by
           where a.item_type = $1 and a.item_id = $2
           order by a.created_at, a.id"#,
        item.kind.as_str(),
        item.id,
    )
    .fetch_all(ex)
    .await?;
    rows.into_iter().map(|r| Ok(attachment!(r))).collect()
}

pub async fn get<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<Attachment, Error> {
    let r = sqlx::query!(
        r#"select a.id, a.organization_id, a.item_type, a.item_id, a.name, a.size,
                  a.content_type, a.created_by, a.created_at,
                  nullif(btrim(u.first_name || ' ' || u.last_name), '') as by_name,
                  u.email as "by_email?"
           from attachments a left join users u on u.id = a.created_by
           where a.id = $1"#,
        id
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    Ok(attachment!(r))
}

/// The attachment's key, wrapped.
pub async fn wrapped_key<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<Vec<u8>, Error> {
    sqlx::query_scalar!("select wrapped_key from attachments where id = $1", id)
        .fetch_optional(ex)
        .await?
        .ok_or(Error::NotFound)
}

pub async fn delete<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<(), Error> {
    let done = sqlx::query!("delete from attachments where id = $1", id)
        .execute(ex)
        .await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

/// Which of `ids` have a row: the files on disk that are still wanted, an
/// attachment's or a document's, which are kept alongside.
pub async fn existing<'e>(ex: impl PgExecutor<'e>, ids: &[Uuid]) -> Result<Vec<Uuid>, Error> {
    Ok(sqlx::query_scalar!(
        r#"select id as "id!" from attachments where id = any($1)
           union all
           select id from document_files where id = any($1)"#,
        ids
    )
    .fetch_all(ex)
    .await?)
}
