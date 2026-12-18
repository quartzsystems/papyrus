// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Saved versions of passwords. Each create, change and restore records one;
//! the newest is the live version. A revision keeps the password's sealed
//! value, TOTP secret and notes as they were, still sealed for the password's
//! id, so restoring one copies them back unopened.

use model::{OffsetDateTime, PasswordAccess, UserId};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::Error;

/// One line of a password's history.
#[derive(Debug, Clone)]
pub struct RevisionSummary {
    pub id: Uuid,
    /// The nine-digit id addresses use: `?version_id=123456789`.
    pub short_id: i64,
    pub created_at: OffsetDateTime,
    pub created_by: Option<UserId>,
    /// Who saved it, while that account exists.
    pub created_by_name: Option<String>,
}

/// A saved version, with its sealed values.
#[derive(Debug, Clone)]
pub struct Revision {
    pub summary: RevisionSummary,
    pub password_id: Uuid,
    pub folder_id: Option<Uuid>,
    pub name: String,
    pub username: String,
    pub url: String,
    pub category: String,
    pub access: PasswordAccess,
    pub access_user_ids: Vec<Uuid>,
    pub access_group_ids: Vec<Uuid>,
    pub password_sealed: Option<Vec<u8>>,
    pub strength: Option<u8>,
    pub otp_sealed: Option<Vec<u8>>,
    pub notes_sealed: Option<Vec<u8>>,
    pub password_changed_at: Option<OffsetDateTime>,
}

/// Records password `id` as it is now, saved by `by`.
pub async fn record(conn: &mut PgConnection, id: Uuid, by: UserId) -> Result<(), Error> {
    sqlx::query!(
        "insert into password_revisions (id, password_id, created_by, folder_id, name, username,
                                         url, category, access, access_user_ids,
                                         access_group_ids, password_sealed, strength,
                                         otp_sealed, notes_sealed, password_changed_at)
         select $2, p.id, $3, p.folder_id, p.name, p.username, p.url, p.category, p.access,
                coalesce((select array_agg(user_id order by user_id) from password_access_users
                          where password_id = p.id), '{}'),
                coalesce((select array_agg(group_id order by group_id) from password_access_groups
                          where password_id = p.id), '{}'),
                p.password_sealed, p.strength, p.otp_sealed, p.notes_sealed, p.password_changed_at
         from passwords p where p.id = $1",
        id,
        Uuid::now_v7(),
        by.as_uuid(),
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Password `id`'s revisions, newest (the live one) first.
pub async fn list<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<Vec<RevisionSummary>, Error> {
    let rows = sqlx::query!(
        r#"select r.id, r.short_id, r.created_at, r.created_by,
                  nullif(btrim(u.first_name || ' ' || u.last_name), '') as by_name,
                  u.email as "by_email?"
           from password_revisions r
           left join users u on u.id = r.created_by
           where r.password_id = $1
           order by r.created_at desc, r.id desc"#,
        id
    )
    .fetch_all(ex)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| RevisionSummary {
            id: r.id,
            short_id: r.short_id,
            created_at: r.created_at,
            created_by: r.created_by.map(UserId::from_uuid),
            created_by_name: r.by_name.or(r.by_email),
        })
        .collect())
}

/// Revision `short_id` of password `id`.
pub async fn get<'e>(ex: impl PgExecutor<'e>, id: Uuid, short_id: i64) -> Result<Revision, Error> {
    let r = sqlx::query!(
        r#"select r.id, r.short_id, r.created_at, r.created_by,
                  nullif(btrim(u.first_name || ' ' || u.last_name), '') as by_name,
                  u.email as "by_email?",
                  r.password_id, r.folder_id, r.name, r.username, r.url, r.category, r.access,
                  r.access_user_ids, r.access_group_ids, r.password_sealed, r.strength,
                  r.otp_sealed, r.notes_sealed, r.password_changed_at
           from password_revisions r
           left join users u on u.id = r.created_by
           where r.password_id = $1 and r.short_id = $2"#,
        id,
        short_id
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    Ok(Revision {
        summary: RevisionSummary {
            id: r.id,
            short_id: r.short_id,
            created_at: r.created_at,
            created_by: r.created_by.map(UserId::from_uuid),
            created_by_name: r.by_name.or(r.by_email),
        },
        password_id: r.password_id,
        folder_id: r.folder_id,
        name: r.name,
        username: r.username,
        url: r.url,
        category: r.category,
        access: PasswordAccess::parse(&r.access)
            .ok_or_else(|| Error::Corrupt(format!("unknown password access {:?}", r.access)))?,
        access_user_ids: r.access_user_ids,
        access_group_ids: r.access_group_ids,
        password_sealed: r.password_sealed,
        strength: r
            .strength
            .map(|s| u8::try_from(s).map_err(|_| Error::Corrupt("bad strength".into())))
            .transpose()?,
        otp_sealed: r.otp_sealed,
        notes_sealed: r.notes_sealed,
        password_changed_at: r.password_changed_at,
    })
}

/// The short id of password `id`'s live revision.
pub async fn latest<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<Option<i64>, Error> {
    Ok(sqlx::query_scalar!(
        "select short_id from password_revisions where password_id = $1
         order by created_at desc, id desc limit 1",
        id
    )
    .fetch_optional(ex)
    .await?)
}

/// Makes `revision` the password's state again: its fields, folder (unless
/// that folder is gone), sealed values and access. The value counts as changed
/// at `password_changed_at`. Records nothing: the caller records the result.
pub async fn apply(
    conn: &mut PgConnection,
    revision: &Revision,
    password_changed_at: Option<OffsetDateTime>,
) -> Result<(), Error> {
    let id = revision.password_id;
    sqlx::query!(
        "update passwords
         set folder_id = (select f.id from password_folders f
                          where f.id = $2 and f.organization_id = passwords.organization_id),
             name = $3, username = $4, url = $5, category = $6,
             password_sealed = $7, strength = $8, otp_sealed = $9, notes_sealed = $10,
             password_changed_at = $11
         where id = $1",
        id,
        revision.folder_id,
        revision.name,
        revision.username,
        revision.url,
        revision.category,
        revision.password_sealed,
        revision.strength.map(i16::from),
        revision.otp_sealed,
        revision.notes_sealed,
        password_changed_at,
    )
    .execute(&mut *conn)
    .await?;
    let users: Vec<UserId> = revision
        .access_user_ids
        .iter()
        .copied()
        .map(UserId::from_uuid)
        .collect();
    let groups: Vec<model::GroupId> = revision
        .access_group_ids
        .iter()
        .copied()
        .map(model::GroupId::from_uuid)
        .collect();
    crate::passwords::set_access(conn, id, revision.access, &users, &groups).await
}
