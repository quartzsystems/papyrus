// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Passwords stored for organizations, their folders, and the organizations'
//! data keys that seal them.

use model::{OffsetDateTime, OrganizationId, PasswordFields, PasswordKind, StoredPassword};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::Error;

/// The purpose of the instance key that wraps organizations' data keys.
pub const ORGANIZATIONS_KEY: &str = "organizations";

/// A folder of passwords.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub id: Uuid,
    pub organization_id: OrganizationId,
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
            category: r.category,
            notes: r.notes,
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

/// Every password of `organization`, archived ones included, by name.
pub async fn list<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
) -> Result<Vec<StoredPassword>, Error> {
    let rows = sqlx::query!(
        r#"select id, short_id, organization_id, folder_id, name, username, url, kind,
                  category, notes, password_sealed is not null as "has_password!",
                  otp_sealed is not null as "has_otp!", strength, password_changed_at,
                  created_at, updated_at, archived_at
           from passwords where organization_id = $1
           order by lower(name), id"#,
        organization.as_uuid()
    )
    .fetch_all(ex)
    .await?;
    rows.into_iter().map(|r| Ok(stored!(r))).collect()
}

/// One password.
pub async fn get<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<StoredPassword, Error> {
    let r = sqlx::query!(
        r#"select id, short_id, organization_id, folder_id, name, username, url, kind,
                  category, notes, password_sealed is not null as "has_password!",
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
                  category, notes, password_sealed is not null as "has_password!",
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

/// A new password. `password` and `otp` are sealed for `id` already.
pub struct NewPassword<'a> {
    pub id: Uuid,
    pub organization: OrganizationId,
    pub folder: Option<Uuid>,
    pub fields: &'a PasswordFields,
    /// The sealed value and its strength.
    pub password: Option<(&'a [u8], u8)>,
    pub otp: Option<&'a [u8]>,
}

pub async fn create(
    conn: &mut PgConnection,
    new: &NewPassword<'_>,
) -> Result<StoredPassword, Error> {
    if let Some(folder) = new.folder {
        check_folder(&mut *conn, new.organization, folder).await?;
    }
    let (sealed, strength) = new.password.unzip();
    sqlx::query!(
        "insert into passwords (id, organization_id, folder_id, name, username, url, kind,
                                category, notes, password_sealed, strength, otp_sealed,
                                password_changed_at)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12,
                 case when $10::bytea is null then null else now() end)",
        new.id,
        new.organization.as_uuid(),
        new.folder,
        new.fields.name,
        new.fields.username,
        new.fields.url,
        PasswordKind::General.as_str(),
        new.fields.category,
        new.fields.notes,
        sealed,
        strength.map(i16::from),
        new.otp,
    )
    .execute(&mut *conn)
    .await?;
    get(&mut *conn, new.id).await
}

/// Changes a password's plain fields and folder.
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
                category = $6, notes = $7
         where id = $1",
        id,
        folder,
        fields.name,
        fields.username,
        fields.url,
        fields.category,
        fields.notes,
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

/// `organization`'s folders, by name.
pub async fn folders<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
) -> Result<Vec<Folder>, Error> {
    let rows = sqlx::query!(
        "select id, organization_id, name, created_at, updated_at from password_folders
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
        "select id, organization_id, name, created_at, updated_at from password_folders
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
        "insert into password_folders (id, organization_id, name) values ($1, $2, $3)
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

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn passwords_and_folders(pool: PgPool) {
        let org = organization(&pool, "Acme").await;
        let mut conn = pool.acquire().await.unwrap();
        let folder = create_folder(&mut *conn, org, "Network").await.unwrap();
        assert!(matches!(
            create_folder(&mut *conn, org, "network").await,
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
                fields: &fields,
                password: Some((b"sealed", 3)),
                otp: None,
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
        let theirs = create_folder(&mut *conn, other, "Network").await.unwrap();
        assert!(matches!(
            update_fields(&mut conn, id, org, Some(theirs.id), &fields).await,
            Err(Error::Invalid(_))
        ));
        set_archived(&mut *conn, id, true).await.unwrap();
        assert!(get(&mut *conn, id).await.unwrap().is_archived());
        assert_eq!(list(&mut *conn, org).await.unwrap().len(), 1);
        assert_eq!(categories(&mut *conn, org).await.unwrap(), ["Network"]);
    }
}
