// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Every kind of documented item of an organization, alike: what the related
//! items picker offers and what a link shows of its other end.

use model::{ItemType, OrganizationId};
use sqlx::PgExecutor;

use crate::{Error, passwords::Viewer, related_items::ItemRef};

/// What a list of items shows of one.
#[derive(Debug, Clone)]
pub struct ItemSummary {
    pub item: ItemRef,
    pub organization_id: OrganizationId,
    /// The nine-digit id of an item with its own page; locations have none.
    pub short_id: Option<i64>,
    pub name: String,
    /// A word about it: a password's category, a location's city, a
    /// document's status.
    pub detail: String,
    pub archived: bool,
}

/// `organization`'s items that `viewer` may see, archived ones included, by
/// kind and then name.
pub async fn in_organization<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
    viewer: Viewer,
) -> Result<Vec<ItemSummary>, Error> {
    let rows = sqlx::query!(
        r#"select kind as "kind!", id as "id!", short_id, name as "name!", detail as "detail!",
                  archived as "archived!"
           from (
               select 'password' as kind, p.id, p.short_id, p.name, p.category as detail,
                      p.archived_at is not null as archived, 1 as rank
               from passwords p
               where p.organization_id = $1
                 and ($3 or p.access = 'organization' or p.created_by = $2
                      or (p.access = 'specific'
                          and (exists (select 1 from password_access_users au
                                       where au.password_id = p.id and au.user_id = $2)
                               or exists (select 1 from password_access_groups ag
                                          join group_members gm on gm.group_id = ag.group_id
                                          where ag.password_id = p.id and gm.user_id = $2))))
               union all
               select 'location', l.id, null::bigint, l.name,
                      case when l.city <> '' then l.city else l.address_1 end,
                      l.archived_at is not null, 2
               from organization_locations l
               where l.organization_id = $1
               union all
               select 'document', d.id, d.short_id, d.name, coalesce(s.name, ''),
                      d.archived_at is not null, 3
               from documents d
               left join document_statuses s on s.id = d.status_id
               where d.organization_id = $1 and document_visible(d, $2, $3)
           ) items
           order by rank, lower(name), id"#,
        organization.as_uuid(),
        viewer.user.as_uuid(),
        viewer.admin,
    )
    .fetch_all(ex)
    .await?;
    rows.into_iter()
        .map(|r| {
            Ok(ItemSummary {
                item: ItemRef {
                    kind: ItemType::parse(&r.kind)
                        .ok_or_else(|| Error::Corrupt(format!("unknown item type {:?}", r.kind)))?,
                    id: r.id,
                },
                organization_id: organization,
                short_id: r.short_id,
                name: r.name,
                detail: r.detail,
                archived: r.archived,
            })
        })
        .collect()
}

/// One item, whoever may see it; the caller checks that.
pub async fn get<'e>(ex: impl PgExecutor<'e>, item: ItemRef) -> Result<ItemSummary, Error> {
    match item.kind {
        ItemType::Password => {
            let p = crate::passwords::get(ex, item.id).await?;
            Ok(ItemSummary {
                item,
                organization_id: p.organization_id,
                short_id: Some(p.short_id),
                archived: p.is_archived(),
                name: p.name,
                detail: p.category,
            })
        }
        ItemType::Document => {
            let d = crate::documents::get(ex, item.id).await?;
            Ok(ItemSummary {
                item,
                organization_id: d.organization_id,
                short_id: Some(d.short_id),
                archived: d.is_archived(),
                name: d.name,
                detail: d.status.map(|s| s.name).unwrap_or_default(),
            })
        }
        ItemType::Location => {
            let r = sqlx::query!(
                "select organization_id, name, city, address_1, archived_at
                 from organization_locations where id = $1",
                item.id
            )
            .fetch_optional(ex)
            .await?
            .ok_or(Error::NotFound)?;
            Ok(ItemSummary {
                item,
                organization_id: OrganizationId::from_uuid(r.organization_id),
                short_id: None,
                name: r.name,
                detail: if r.city.is_empty() {
                    r.address_1
                } else {
                    r.city
                },
                archived: r.archived_at.is_some(),
            })
        }
    }
}

/// The organization an item belongs to.
pub async fn organization_of<'e>(
    ex: impl PgExecutor<'e>,
    item: ItemRef,
) -> Result<OrganizationId, Error> {
    match item.kind {
        ItemType::Password => crate::passwords::organization_of(ex, item.id).await,
        ItemType::Document => crate::documents::organization_of(ex, item.id).await,
        ItemType::Location => sqlx::query_scalar!(
            "select organization_id from organization_locations where id = $1",
            item.id
        )
        .fetch_optional(ex)
        .await?
        .map(OrganizationId::from_uuid)
        .ok_or(Error::NotFound),
    }
}
