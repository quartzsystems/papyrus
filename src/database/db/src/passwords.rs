// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Passwords stored for organizations, their folders, and the organizations'
//! data keys that seal them.

use model::{
    GroupId, OffsetDateTime, OrganizationId, PasswordAccess, PasswordFields, PasswordKind,
    StoredPassword, UserId,
};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::Error;

/// The purpose of the instance key that wraps organizations' data keys.
pub const ORGANIZATIONS_KEY: &str = "organizations";

/// The associated data a password's value is sealed with: what the column is,
/// then the password id. Each sealed column has its own, so a value moved to
/// another column, or another row, does not open.
pub fn password_aad(id: Uuid) -> Vec<u8> {
    aad(b"password:", id)
}

/// The associated data of a password's TOTP secret; see [`password_aad`].
pub fn otp_aad(id: Uuid) -> Vec<u8> {
    aad(b"otp:", id)
}

/// The associated data of a password's notes; see [`password_aad`].
pub fn notes_aad(id: Uuid) -> Vec<u8> {
    aad(b"notes:", id)
}

fn aad(purpose: &[u8], id: Uuid) -> Vec<u8> {
    let mut v = purpose.to_vec();
    v.extend_from_slice(id.as_bytes());
    v
}

/// A folder of passwords.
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

/// `organization`'s data key, created on first use and stored wrapped by
/// `wrapping` (the `organizations` instance key). Two requests creating it at
/// once agree on one: the insert does nothing if a row appeared, and the stored
/// row is what both read back.
pub async fn organization_key(
    conn: &mut PgConnection,
    wrapping: &vault::DataKey,
    organization: OrganizationId,
) -> Result<vault::DataKey, Error> {
    let owner = organization.as_uuid();
    let owner = owner.as_bytes();
    let wrapped = match stored_key(&mut *conn, organization).await? {
        Some(w) => w,
        None => {
            let key = vault::DataKey::generate()
                .map_err(|e| Error::Corrupt(format!("creating a data key failed: {e}")))?;
            let wrapped = wrapping
                .wrap(&key, owner)
                .map_err(|e| Error::Corrupt(format!("wrapping a data key failed: {e}")))?;
            sqlx::query!(
                "insert into organization_keys (organization_id, wrapped_key) values ($1, $2)
                 on conflict (organization_id) do nothing",
                organization.as_uuid(),
                wrapped,
            )
            .execute(&mut *conn)
            .await?;
            stored_key(&mut *conn, organization)
                .await?
                .ok_or(Error::NotFound)?
        }
    };
    wrapping.unwrap_key(&wrapped, owner).map_err(|_| {
        Error::Corrupt(format!(
            "the data key of organization {organization} does not unwrap"
        ))
    })
}

async fn stored_key<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
) -> Result<Option<Vec<u8>>, Error> {
    Ok(sqlx::query_scalar!(
        "select wrapped_key from organization_keys where organization_id = $1",
        organization.as_uuid()
    )
    .fetch_optional(ex)
    .await?)
}

macro_rules! stored {
    ($r:expr) => {{
        let r = $r;
        StoredPassword {
            id: r.id,
            short_id: r.short_id,
            organization_id: OrganizationId::from_uuid(r.organization_id),
            folder_id: r.folder_id,
            name: r.name,
            username: r.username,
            url: r.url,
            kind: PasswordKind::parse(&r.kind)
                .ok_or_else(|| Error::Corrupt(format!("unknown password kind {:?}", r.kind)))?,
            document_id: r.document_id,
            category: r.category,
            has_notes: r.has_notes,
            access: PasswordAccess::parse(&r.access)
                .ok_or_else(|| Error::Corrupt(format!("unknown password access {:?}", r.access)))?,
            created_by: r.created_by.map(UserId::from_uuid),
            has_password: r.has_password,
            has_otp: r.has_otp,
            strength: r
                .strength
                .map(|s| u8::try_from(s).map_err(|_| Error::Corrupt("bad strength".into())))
                .transpose()?,
            password_changed_at: r.password_changed_at,
            created_at: r.created_at,
            updated_at: r.updated_at,
            archived_at: r.archived_at,
        }
    }};
}

/// Who is looking: administrators see every password of the organizations
/// they access; others what the password's access allows.
#[derive(Debug, Clone, Copy)]
pub struct Viewer {
    pub user: UserId,
    pub admin: bool,
}

/// The passwords of `organization` `viewer` may see, archived ones included,
/// by name.
pub async fn list<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
    viewer: Viewer,
) -> Result<Vec<StoredPassword>, Error> {
    let rows = sqlx::query!(
        r#"select id, short_id, organization_id, folder_id, name, username, url, kind,
                  document_id, category, notes_sealed is not null as "has_notes!", access, created_by,
                  password_sealed is not null as "has_password!",
                  otp_sealed is not null as "has_otp!", strength, password_changed_at,
                  created_at, updated_at, archived_at
           from passwords p
           where organization_id = $1
             and ($3 or p.access = 'organization' or p.created_by = $2
                  or (p.access = 'specific'
                      and (exists (select 1 from password_access_users au
                                   where au.password_id = p.id and au.user_id = $2)
                           or exists (select 1 from password_access_groups ag
                                      join group_members gm on gm.group_id = ag.group_id
                                      where ag.password_id = p.id and gm.user_id = $2))))
           order by lower(name), id"#,
        organization.as_uuid(),
        viewer.user.as_uuid(),
        viewer.admin,
    )
    .fetch_all(ex)
    .await?;
    rows.into_iter().map(|r| Ok(stored!(r))).collect()
}

/// Whether `viewer` may see password `id` (given access to its organization).
pub async fn visible<'e>(ex: impl PgExecutor<'e>, id: Uuid, viewer: Viewer) -> Result<bool, Error> {
    Ok(sqlx::query_scalar!(
        r#"select ($3 or p.access = 'organization' or p.created_by = $2
                   or (p.access = 'specific'
                       and (exists (select 1 from password_access_users au
                                    where au.password_id = p.id and au.user_id = $2)
                            or exists (select 1 from password_access_groups ag
                                       join group_members gm on gm.group_id = ag.group_id
                                       where ag.password_id = p.id and gm.user_id = $2))))
                  as "visible!"
           from passwords p where p.id = $1"#,
        id,
        viewer.user.as_uuid(),
        viewer.admin,
    )
    .fetch_optional(ex)
    .await?
    .unwrap_or(false))
}

/// How many passwords of `organization` `viewer` may see, archived ones left out.
pub async fn count_visible<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
    viewer: Viewer,
) -> Result<i64, Error> {
    Ok(sqlx::query_scalar!(
        r#"select count(*) as "count!" from passwords p
           where organization_id = $1 and archived_at is null
             and ($3 or p.access = 'organization' or p.created_by = $2
                  or (p.access = 'specific'
                      and (exists (select 1 from password_access_users au
                                   where au.password_id = p.id and au.user_id = $2)
                           or exists (select 1 from password_access_groups ag
                                      join group_members gm on gm.group_id = ag.group_id
                                      where ag.password_id = p.id and gm.user_id = $2))))"#,
        organization.as_uuid(),
        viewer.user.as_uuid(),
        viewer.admin,
    )
    .fetch_one(ex)
    .await?)
}

/// The users and groups given access to a password with `specific` access.
pub async fn access_lists(
    conn: &mut PgConnection,
    id: Uuid,
) -> Result<(Vec<UserId>, Vec<GroupId>), Error> {
    let users = sqlx::query_scalar!(
        "select user_id from password_access_users where password_id = $1 order by user_id",
        id
    )
    .fetch_all(&mut *conn)
    .await?;
    let groups = sqlx::query_scalar!(
        "select group_id from password_access_groups where password_id = $1 order by group_id",
        id
    )
    .fetch_all(&mut *conn)
    .await?;
    Ok((
        users.into_iter().map(UserId::from_uuid).collect(),
        groups.into_iter().map(GroupId::from_uuid).collect(),
    ))
}

/// Sets who may see a password. The lists are kept only for `specific`.
pub async fn set_access(
    conn: &mut PgConnection,
    id: Uuid,
    access: PasswordAccess,
    users: &[UserId],
    groups: &[GroupId],
) -> Result<(), Error> {
    sqlx::query!(
        "update passwords set access = $2 where id = $1",
        id,
        access.as_str()
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "delete from password_access_users where password_id = $1",
        id
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "delete from password_access_groups where password_id = $1",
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
        "insert into password_access_users (password_id, user_id)
         select $1, u.id from users u where u.id = any($2) and u.archived_at is null",
        id,
        &users,
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "insert into password_access_groups (password_id, group_id)
         select $1, g.id from groups g where g.id = any($2)",
        id,
        &groups,
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Someone who may be given access to an organization's password.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub id: Uuid,
    pub name: String,
    pub email: Option<String>,
}

/// The active users who can access `organization`, and every group, by name:
/// whom a password's access can name.
pub async fn access_candidates(
    conn: &mut PgConnection,
    organization: OrganizationId,
) -> Result<(Vec<Candidate>, Vec<Candidate>), Error> {
    let users = sqlx::query!(
        r#"select u.id, u.first_name, u.last_name, u.email from users u
           where u.archived_at is null
             and (u.all_organizations or u.role = 'admin'
                  or exists (select 1 from user_organizations uo
                             where uo.user_id = u.id and uo.organization_id = $1)
                  or exists (select 1 from group_members gm
                             join group_organizations go on go.group_id = gm.group_id
                             where gm.user_id = u.id and go.organization_id = $1))
           order by lower(u.first_name), lower(u.last_name), u.email"#,
        organization.as_uuid()
    )
    .fetch_all(&mut *conn)
    .await?;
    let groups = sqlx::query!("select id, name from groups order by lower(name)")
        .fetch_all(&mut *conn)
        .await?;
    Ok((
        users
            .into_iter()
            .map(|u| Candidate {
                id: u.id,
                name: format!("{} {}", u.first_name, u.last_name)
                    .trim()
                    .to_owned(),
                email: Some(u.email),
            })
            .collect(),
        groups
            .into_iter()
            .map(|g| Candidate {
                id: g.id,
                name: g.name,
                email: None,
            })
            .collect(),
    ))
}

/// One password.
pub async fn get<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<StoredPassword, Error> {
    let r = sqlx::query!(
        r#"select id, short_id, organization_id, folder_id, name, username, url, kind,
                  document_id, category, notes_sealed is not null as "has_notes!", access, created_by,
                  password_sealed is not null as "has_password!",
                  otp_sealed is not null as "has_otp!", strength, password_changed_at,
                  created_at, updated_at, archived_at
           from passwords where id = $1"#,
        id
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    Ok(stored!(r))
}

/// One password, locked until the transaction ends.
pub async fn get_for_update<'e>(
    ex: impl PgExecutor<'e>,
    id: Uuid,
) -> Result<StoredPassword, Error> {
    let r = sqlx::query!(
        r#"select id, short_id, organization_id, folder_id, name, username, url, kind,
                  document_id, category, notes_sealed is not null as "has_notes!", access, created_by,
                  password_sealed is not null as "has_password!",
                  otp_sealed is not null as "has_otp!", strength, password_changed_at,
                  created_at, updated_at, archived_at
           from passwords where id = $1 for update"#,
        id
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    Ok(stored!(r))
}

pub async fn id_for_short_id<'e>(ex: impl PgExecutor<'e>, short_id: i64) -> Result<Uuid, Error> {
    sqlx::query_scalar!("select id from passwords where short_id = $1", short_id)
        .fetch_optional(ex)
        .await?
        .ok_or(Error::NotFound)
}

/// The organization a password belongs to.
pub async fn organization_of<'e>(
    ex: impl PgExecutor<'e>,
    id: Uuid,
) -> Result<OrganizationId, Error> {
    sqlx::query_scalar!("select organization_id from passwords where id = $1", id)
        .fetch_optional(ex)
        .await?
        .map(OrganizationId::from_uuid)
        .ok_or(Error::NotFound)
}

/// A new password. `password`, `otp` and `notes` are sealed for `id` already.
pub struct NewPassword<'a> {
    pub id: Uuid,
    pub organization: OrganizationId,
    pub folder: Option<Uuid>,
    /// The document it is embedded in, which the caller checks is of
    /// `organization`; it is then in no folder, and related to the document.
    pub document: Option<Uuid>,
    pub fields: &'a PasswordFields,
    /// The sealed value and its strength.
    pub password: Option<(&'a [u8], u8)>,
    pub otp: Option<&'a [u8]>,
    pub notes: Option<&'a [u8]>,
    pub created_by: UserId,
}

pub async fn create(
    conn: &mut PgConnection,
    new: &NewPassword<'_>,
) -> Result<StoredPassword, Error> {
    if let Some(folder) = new.folder {
        if new.document.is_some() {
            return Err(Error::Invalid("an embedded password is in no folder"));
        }
        check_folder(&mut *conn, new.organization, folder).await?;
    }
    let (sealed, strength) = new.password.unzip();
    let kind = if new.document.is_some() {
        PasswordKind::Embedded
    } else {
        PasswordKind::General
    };
    sqlx::query!(
        "insert into passwords (id, organization_id, folder_id, name, username, url, kind,
                                category, notes_sealed, password_sealed, strength, otp_sealed,
                                created_by, password_changed_at, document_id)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13,
                 case when $10::bytea is null then null else now() end, $14)",
        new.id,
        new.organization.as_uuid(),
        new.folder,
        new.fields.name,
        new.fields.username,
        new.fields.url,
        kind.as_str(),
        new.fields.category,
        new.notes,
        sealed,
        strength.map(i16::from),
        new.otp,
        new.created_by.as_uuid(),
        new.document,
    )
    .execute(&mut *conn)
    .await?;
    if let Some(document) = new.document {
        crate::related_items::add(
            &mut *conn,
            new.organization,
            crate::related_items::ItemRef::document(document),
            crate::related_items::ItemRef::password(new.id),
            new.created_by,
        )
        .await?;
    }
    get(&mut *conn, new.id).await
}

/// Changes a password's plain fields and folder. Notes are sealed: see
/// [`set_notes`].
pub async fn update_fields(
    conn: &mut PgConnection,
    id: Uuid,
    organization: OrganizationId,
    folder: Option<Uuid>,
    fields: &PasswordFields,
) -> Result<(), Error> {
    if let Some(folder) = folder {
        check_folder(&mut *conn, organization, folder).await?;
    }
    sqlx::query!(
        "update passwords set folder_id = $2, name = $3, username = $4, url = $5,
                category = $6
         where id = $1",
        id,
        folder,
        fields.name,
        fields.username,
        fields.url,
        fields.category,
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Replaces (or with `None` removes) the sealed password; marks it changed now.
pub async fn set_password<'e>(
    ex: impl PgExecutor<'e>,
    id: Uuid,
    password: Option<(&[u8], u8)>,
) -> Result<(), Error> {
    let (sealed, strength) = password.unzip();
    sqlx::query!(
        "update passwords set password_sealed = $2, strength = $3, password_changed_at = now()
         where id = $1",
        id,
        sealed,
        strength.map(i16::from),
    )
    .execute(ex)
    .await?;
    Ok(())
}

/// Replaces (or with `None` removes) the sealed TOTP secret.
pub async fn set_otp<'e>(
    ex: impl PgExecutor<'e>,
    id: Uuid,
    otp: Option<&[u8]>,
) -> Result<(), Error> {
    sqlx::query!(
        "update passwords set otp_sealed = $2 where id = $1",
        id,
        otp
    )
    .execute(ex)
    .await?;
    Ok(())
}

/// Replaces (or with `None` removes) the sealed notes.
pub async fn set_notes<'e>(
    ex: impl PgExecutor<'e>,
    id: Uuid,
    notes: Option<&[u8]>,
) -> Result<(), Error> {
    sqlx::query!(
        "update passwords set notes_sealed = $2 where id = $1",
        id,
        notes
    )
    .execute(ex)
    .await?;
    Ok(())
}

/// The sealed notes, if there are any.
pub async fn sealed_notes<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<Option<Vec<u8>>, Error> {
    sqlx::query_scalar!("select notes_sealed from passwords where id = $1", id)
        .fetch_optional(ex)
        .await?
        .ok_or(Error::NotFound)
}

/// The sealed password, if there is one.
pub async fn sealed_password<'e>(
    ex: impl PgExecutor<'e>,
    id: Uuid,
) -> Result<Option<Vec<u8>>, Error> {
    sqlx::query_scalar!("select password_sealed from passwords where id = $1", id)
        .fetch_optional(ex)
        .await?
        .ok_or(Error::NotFound)
}

/// The sealed TOTP secret, if there is one.
pub async fn sealed_otp<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<Option<Vec<u8>>, Error> {
    sqlx::query_scalar!("select otp_sealed from passwords where id = $1", id)
        .fetch_optional(ex)
        .await?
        .ok_or(Error::NotFound)
}

/// Archives or restores a password.
pub async fn set_archived<'e>(
    ex: impl PgExecutor<'e>,
    id: Uuid,
    archived: bool,
) -> Result<(), Error> {
    sqlx::query!(
        "update passwords set archived_at = case when $2 then now() else null end where id = $1",
        id,
        archived,
    )
    .execute(ex)
    .await?;
    Ok(())
}

/// The categories in use in `organization`, for suggestions.
pub async fn categories<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
) -> Result<Vec<String>, Error> {
    Ok(sqlx::query_scalar!(
        r#"select distinct category as "category!" from passwords
           where organization_id = $1 and category <> '' order by 1"#,
        organization.as_uuid()
    )
    .fetch_all(ex)
    .await?)
}

// Folders.

fn folder_conflict(e: sqlx::Error) -> Error {
    match e {
        sqlx::Error::Database(d)
            if d.is_unique_violation() && d.constraint() == Some("password_folders_name_key") =>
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
        r#"select exists (select 1 from password_folders where id = $1 and organization_id = $2)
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
        "select id, short_id, organization_id, parent_id, name, created_at, updated_at from password_folders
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
        "select id, short_id, organization_id, parent_id, name, created_at, updated_at from password_folders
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
        "insert into password_folders (id, organization_id, parent_id, name) values ($1, $2, $3, $4)",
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
                   select id, parent_id from password_folders where id = $1
                   union all
                   select f.id, f.parent_id from password_folders f join above a on f.id = a.parent_id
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
        "update password_folders set parent_id = $2 where id = $1",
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

/// Deletes a folder. What it holds, folders and passwords alike, moves up one
/// level, into its parent; a folder inside it named like one already there is
/// `Conflict("folder_name_taken")`, and nothing changes.
pub async fn delete_folder(conn: &mut PgConnection, id: Uuid) -> Result<(), Error> {
    let parent = folder(&mut *conn, id).await?.parent_id;
    sqlx::query!(
        "update password_folders set parent_id = $2 where parent_id = $1",
        id,
        parent
    )
    .execute(&mut *conn)
    .await
    .map_err(folder_conflict)?;
    sqlx::query!(
        "update passwords set folder_id = $2 where folder_id = $1",
        id,
        parent
    )
    .execute(&mut *conn)
    .await?;
    let done = sqlx::query!("delete from password_folders where id = $1", id)
        .execute(&mut *conn)
        .await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

pub async fn rename_folder<'e>(ex: impl PgExecutor<'e>, id: Uuid, name: &str) -> Result<(), Error> {
    let done = sqlx::query!(
        "update password_folders set name = $2 where id = $1",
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

/// What [`convert_sealing`] did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Conversion {
    /// Values and TOTP secrets sealed again with their own associated data.
    pub resealed: u64,
}

/// Brings every stored password to the current sealing: the value and TOTP
/// secret under [`password_aad`] and [`otp_aad`] (they were both sealed with
/// the bare id before). Plaintext notes, the other old form, are gone with
/// migration 0021. One transaction per organization; running it again changes
/// nothing. A value that opens with neither the old nor the new associated
/// data is an error naming the password, and nothing more of that
/// organization is changed.
pub async fn convert_sealing(
    pool: &sqlx::PgPool,
    wrapping: &vault::DataKey,
) -> Result<Conversion, Error> {
    let organizations = sqlx::query_scalar!(
        "select distinct organization_id from passwords order by organization_id"
    )
    .fetch_all(pool)
    .await?;
    let mut done = Conversion::default();
    for organization in organizations {
        let organization = OrganizationId::from_uuid(organization);
        let mut tx = pool.begin().await?;
        let rows = sqlx::query!(
            "select id, password_sealed, otp_sealed from passwords
             where organization_id = $1 order by id for update",
            organization.as_uuid()
        )
        .fetch_all(&mut *tx)
        .await?;
        let key = organization_key(&mut tx, wrapping, organization).await?;
        for r in rows {
            let password = reseal(&key, r.password_sealed, &password_aad(r.id), r.id, "value")?;
            let otp = reseal(&key, r.otp_sealed, &otp_aad(r.id), r.id, "TOTP secret")?;
            if password.is_none() && otp.is_none() {
                continue;
            }
            done.resealed += u64::from(password.is_some()) + u64::from(otp.is_some());
            sqlx::query!(
                "update passwords
                 set password_sealed = coalesce($2, password_sealed),
                     otp_sealed = coalesce($3, otp_sealed)
                 where id = $1",
                r.id,
                password,
                otp,
            )
            .execute(&mut *tx)
            .await?;
        }
        // Revisions keep copies of the same values (migration 0024 copied
        // them as they were), sealed for the password's id.
        let revisions = sqlx::query!(
            "select r.id, r.password_id, r.password_sealed, r.otp_sealed
             from password_revisions r join passwords p on p.id = r.password_id
             where p.organization_id = $1 order by r.id for update of r",
            organization.as_uuid()
        )
        .fetch_all(&mut *tx)
        .await?;
        for r in revisions {
            let id = r.password_id;
            let password = reseal(&key, r.password_sealed, &password_aad(id), id, "value")?;
            let otp = reseal(&key, r.otp_sealed, &otp_aad(id), id, "TOTP secret")?;
            if password.is_none() && otp.is_none() {
                continue;
            }
            done.resealed += u64::from(password.is_some()) + u64::from(otp.is_some());
            sqlx::query!(
                "update password_revisions
                 set password_sealed = coalesce($2, password_sealed),
                     otp_sealed = coalesce($3, otp_sealed)
                 where id = $1",
                r.id,
                password,
                otp,
            )
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
    }
    Ok(done)
}

/// `Some(resealed)` for a value still sealed the old way (the bare id as
/// associated data), `None` if it is current or absent.
fn reseal(
    key: &vault::DataKey,
    sealed: Option<Vec<u8>>,
    aad: &[u8],
    id: Uuid,
    what: &str,
) -> Result<Option<Vec<u8>>, Error> {
    let Some(sealed) = sealed else {
        return Ok(None);
    };
    if key.open(&sealed, aad).is_ok() {
        return Ok(None);
    }
    let plain = key.open(&sealed, id.as_bytes()).map_err(|_| {
        Error::Corrupt(format!(
            "the {what} of password {id} opens with neither the old nor the new associated data"
        ))
    })?;
    key.seal(&plain, aad)
        .map(Some)
        .map_err(|e| Error::Corrupt(format!("sealing the {what} of password {id} failed: {e}")))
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

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn organization_keys_are_kept_and_bound(pool: PgPool) {
        let org = organization(&pool, "Acme").await;
        let wrapping = vault::DataKey::generate().unwrap();
        let mut conn = pool.acquire().await.unwrap();
        let a = organization_key(&mut conn, &wrapping, org).await.unwrap();
        let b = organization_key(&mut conn, &wrapping, org).await.unwrap();
        let sealed = a.seal(b"x", b"row").unwrap();
        assert_eq!(b.open(&sealed, b"row").unwrap().as_slice(), b"x");
        let other = vault::DataKey::generate().unwrap();
        assert!(matches!(
            organization_key(&mut conn, &other, org).await,
            Err(Error::Corrupt(_))
        ));
    }

    async fn user(pool: &PgPool, email: &str) -> UserId {
        let new = model::NewUser::new(email, "First", "", model::Role::Editor).unwrap();
        crate::users::create(&mut pool.acquire().await.unwrap(), &new, "hash")
            .await
            .unwrap()
            .id
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn passwords_and_folders(pool: PgPool) {
        let org = organization(&pool, "Acme").await;
        let owner = user(&pool, "owner@example.com").await;
        let mut conn = pool.acquire().await.unwrap();
        let folder = create_folder(&mut conn, org, None, "Network")
            .await
            .unwrap();
        assert!(matches!(
            create_folder(&mut conn, org, None, "network").await,
            Err(Error::Conflict("folder_name_taken"))
        ));
        let fields = PasswordFields::new("Router", "admin", "10.0.0.1", "Network", "").unwrap();
        let id = Uuid::now_v7();
        let p = create(
            &mut conn,
            &NewPassword {
                id,
                organization: org,
                folder: Some(folder.id),
                document: None,
                fields: &fields,
                password: Some((b"sealed", 3)),
                otp: None,
                notes: None,
                created_by: owner,
            },
        )
        .await
        .unwrap();
        assert!(p.has_password && !p.has_otp);
        assert_eq!(p.strength, Some(3));
        assert!(p.password_changed_at.is_some());
        assert!((100_000_000..1_000_000_000).contains(&p.short_id));
        assert_eq!(id_for_short_id(&mut *conn, p.short_id).await.unwrap(), id);
        assert_eq!(
            sealed_password(&mut *conn, id).await.unwrap().unwrap(),
            b"sealed"
        );

        set_otp(&mut *conn, id, Some(b"otp")).await.unwrap();
        set_password(&mut *conn, id, None).await.unwrap();
        let p = get(&mut *conn, id).await.unwrap();
        assert!(!p.has_password && p.has_otp && p.strength.is_none());

        // A folder of another organization is refused.
        let other = organization(&pool, "Globex").await;
        let theirs = create_folder(&mut conn, other, None, "Network")
            .await
            .unwrap();
        assert!(matches!(
            update_fields(&mut conn, id, org, Some(theirs.id), &fields).await,
            Err(Error::Invalid(_))
        ));
        set_archived(&mut *conn, id, true).await.unwrap();
        assert!(get(&mut *conn, id).await.unwrap().is_archived());
        let me = Viewer {
            user: owner,
            admin: false,
        };
        assert_eq!(list(&mut *conn, org, me).await.unwrap().len(), 1);
        assert_eq!(categories(&mut *conn, org).await.unwrap(), ["Network"]);
        assert_eq!(count_visible(&mut *conn, org, me).await.unwrap(), 0);

        // Private: only its creator and administrators.
        set_archived(&mut *conn, id, false).await.unwrap();
        let other = Viewer {
            user: user(&pool, "other@example.com").await,
            admin: false,
        };
        let admin = Viewer {
            user: other.user,
            admin: true,
        };
        set_access(&mut conn, id, PasswordAccess::Private, &[other.user], &[])
            .await
            .unwrap();
        assert!(visible(&mut *conn, id, me).await.unwrap());
        assert!(!visible(&mut *conn, id, other).await.unwrap());
        assert!(visible(&mut *conn, id, admin).await.unwrap());
        assert!(list(&mut *conn, org, other).await.unwrap().is_empty());
        assert_eq!(access_lists(&mut conn, id).await.unwrap().0, []);

        // Specific: the users named, and members of the groups named.
        set_access(&mut conn, id, PasswordAccess::Specific, &[other.user], &[])
            .await
            .unwrap();
        assert!(visible(&mut *conn, id, other).await.unwrap());
        assert_eq!(count_visible(&mut *conn, org, other).await.unwrap(), 1);
        assert_eq!(access_lists(&mut conn, id).await.unwrap().0, [other.user]);

        // Deleting a folder moves its passwords out.
        let f2 = create_folder(&mut conn, org, None, "Servers")
            .await
            .unwrap();
        update_fields(&mut conn, id, org, Some(f2.id), &fields)
            .await
            .unwrap();
        delete_folder(&mut conn, f2.id).await.unwrap();
        assert_eq!(get(&mut *conn, id).await.unwrap().folder_id, None);
        assert!(matches!(
            delete_folder(&mut conn, f2.id).await,
            Err(Error::NotFound)
        ));
    }
}
