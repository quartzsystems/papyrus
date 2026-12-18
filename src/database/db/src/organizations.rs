// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Client organizations.

use model::{NewOrganization, Organization, OrganizationId};
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::Error;

macro_rules! to_org {
    ($r:expr) => {
        Organization {
            id: OrganizationId::from_uuid($r.id),
            name: $r.name,
            short_name: $r.short_name,
            created_at: $r.created_at,
            updated_at: $r.updated_at,
            archived_at: $r.archived_at,
        }
    };
}

pub async fn create<'e>(
    ex: impl PgExecutor<'e>,
    new: &NewOrganization,
) -> Result<Organization, Error> {
    let r = sqlx::query!(
        r#"insert into organizations (id, name, short_name) values ($1, $2, $3)
           returning id, name, short_name, created_at, updated_at, archived_at"#,
        OrganizationId::new().as_uuid(),
        new.name,
        new.short_name,
    )
    .fetch_one(ex)
    .await?;
    Ok(to_org!(r))
}

pub async fn get<'e>(ex: impl PgExecutor<'e>, id: OrganizationId) -> Result<Organization, Error> {
    let r = sqlx::query!(
        r#"select id, name, short_name, created_at, updated_at, archived_at
           from organizations where id = $1"#,
        id.as_uuid(),
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    Ok(to_org!(r))
}

/// Like [`get`], but locks the row until the transaction ends.
pub async fn get_for_update<'e>(
    ex: impl PgExecutor<'e>,
    id: OrganizationId,
) -> Result<Organization, Error> {
    let r = sqlx::query!(
        r#"select id, name, short_name, created_at, updated_at, archived_at
           from organizations where id = $1 for update"#,
        id.as_uuid(),
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    Ok(to_org!(r))
}

/// One page of organizations in creation order (ids are UUIDv7), starting
/// after `after`. Fetches up to `limit` rows; `only` limits them to the given
/// organizations.
pub async fn list<'e>(
    ex: impl PgExecutor<'e>,
    after: Option<OrganizationId>,
    limit: i64,
    include_archived: bool,
    only: Option<&[OrganizationId]>,
) -> Result<Vec<Organization>, Error> {
    let only: Option<Vec<Uuid>> = only.map(|o| o.iter().map(|id| id.as_uuid()).collect());
    let rows = sqlx::query!(
        r#"select id, name, short_name, created_at, updated_at, archived_at
           from organizations
           where ($1::uuid is null or id > $1)
             and ($2 or archived_at is null)
             and ($4::uuid[] is null or id = any($4))
           order by id
           limit $3"#,
        after.map(|a| a.as_uuid()),
        include_archived,
        limit,
        only.as_deref(),
    )
    .fetch_all(ex)
    .await?;
    Ok(rows.into_iter().map(|r| to_org!(r)).collect())
}

/// Adds a new organization to every group that takes new organizations
/// automatically.
pub async fn add_to_auto_groups<'e>(
    ex: impl PgExecutor<'e>,
    id: OrganizationId,
) -> Result<(), Error> {
    sqlx::query!(
        "insert into group_organizations (group_id, organization_id)
         select id, $1 from groups where auto_add_organizations",
        id.as_uuid(),
    )
    .execute(ex)
    .await?;
    Ok(())
}

/// Stores the editable fields of `org`.
pub async fn update<'e>(
    ex: impl PgExecutor<'e>,
    org: &Organization,
) -> Result<Organization, Error> {
    let r = sqlx::query!(
        r#"update organizations set name = $2, short_name = $3 where id = $1
           returning id, name, short_name, created_at, updated_at, archived_at"#,
        org.id.as_uuid(),
        org.name,
        org.short_name,
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    Ok(to_org!(r))
}

/// Marks an organization archived. Archived organizations are kept forever.
pub async fn archive<'e>(
    ex: impl PgExecutor<'e>,
    id: OrganizationId,
) -> Result<Organization, Error> {
    let r = sqlx::query!(
        r#"update organizations set archived_at = now() where id = $1 and archived_at is null
           returning id, name, short_name, created_at, updated_at, archived_at"#,
        id.as_uuid(),
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::Conflict("the organization is already archived"))?;
    Ok(to_org!(r))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::PgPool;

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn crud_and_archive(pool: PgPool) {
        let org = create(&pool, &NewOrganization::new("Acme", Some("AC")).unwrap())
            .await
            .unwrap();
        assert_eq!(get(&pool, org.id).await.unwrap(), org);

        let mut next = org.clone();
        next.name = "Acme Ltd".into();
        let updated = update(&pool, &next).await.unwrap();
        assert_eq!(updated.name, "Acme Ltd");
        assert!(updated.updated_at >= org.updated_at);

        let archived = archive(&pool, org.id).await.unwrap();
        assert!(archived.is_archived());
        assert!(matches!(
            archive(&pool, org.id).await,
            Err(Error::Conflict(_))
        ));
        assert!(matches!(
            get(&pool, OrganizationId::new()).await,
            Err(Error::NotFound)
        ));
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn list_pages_in_creation_order(pool: PgPool) {
        let mut ids = Vec::new();
        for i in 0..5 {
            let o = create(
                &pool,
                &NewOrganization::new(&format!("Org {i}"), None).unwrap(),
            )
            .await
            .unwrap();
            ids.push(o.id);
        }
        archive(&pool, ids[4]).await.unwrap();

        let first = list(&pool, None, 2, false, None).await.unwrap();
        assert_eq!(first.iter().map(|o| o.id).collect::<Vec<_>>(), ids[0..2]);
        let second = list(&pool, Some(ids[1]), 10, false, None).await.unwrap();
        assert_eq!(second.iter().map(|o| o.id).collect::<Vec<_>>(), ids[2..4]);
        let all = list(&pool, None, 10, true, None).await.unwrap();
        assert_eq!(all.len(), 5);
    }
}
