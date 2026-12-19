// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Links between two items of one organization. A link is stored once and
//! shown on both items, whichever one it was added from.

use model::{ItemType, OffsetDateTime, OrganizationId, UserId};
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::Error;

/// One item, by kind and id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemRef {
    pub kind: ItemType,
    pub id: Uuid,
}

impl ItemRef {
    pub const fn password(id: Uuid) -> Self {
        Self {
            kind: ItemType::Password,
            id,
        }
    }

    pub const fn document(id: Uuid) -> Self {
        Self {
            kind: ItemType::Document,
            id,
        }
    }
}

/// A stored link.
#[derive(Debug, Clone)]
pub struct Link {
    pub id: Uuid,
    pub organization_id: OrganizationId,
    pub source: ItemRef,
    pub target: ItemRef,
    pub created_at: OffsetDateTime,
}

impl Link {
    /// The end that is not `item`.
    pub fn other(&self, item: ItemRef) -> ItemRef {
        if self.source == item {
            self.target
        } else {
            self.source
        }
    }
}

fn item(kind: &str, id: Uuid) -> Result<ItemRef, Error> {
    Ok(ItemRef {
        kind: ItemType::parse(kind)
            .ok_or_else(|| Error::Corrupt(format!("unknown item type {kind:?}")))?,
        id,
    })
}

/// Links `source` to `target` in `organization`. Both must be of it, which the
/// caller checks. An item cannot be linked to itself, or twice to another.
pub async fn add<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
    source: ItemRef,
    target: ItemRef,
    by: UserId,
) -> Result<Link, Error> {
    if source == target {
        return Err(Error::Invalid("an item cannot be related to itself"));
    }
    let r = sqlx::query!(
        "insert into related_items (id, organization_id, source_type, source_id, target_type,
                                    target_id, created_by)
         values ($1, $2, $3, $4, $5, $6, $7)
         returning id, organization_id, created_at",
        Uuid::now_v7(),
        organization.as_uuid(),
        source.kind.as_str(),
        source.id,
        target.kind.as_str(),
        target.id,
        by.as_uuid(),
    )
    .fetch_one(ex)
    .await
    .map_err(|e| match e {
        sqlx::Error::Database(d)
            if d.is_unique_violation() && d.constraint() == Some("related_items_pair_key") =>
        {
            Error::Conflict("already_related")
        }
        other => other.into(),
    })?;
    Ok(Link {
        id: r.id,
        organization_id: OrganizationId::from_uuid(r.organization_id),
        source,
        target,
        created_at: r.created_at,
    })
}

/// The links of `item`, oldest first.
pub async fn of<'e>(ex: impl PgExecutor<'e>, of: ItemRef) -> Result<Vec<Link>, Error> {
    let rows = sqlx::query!(
        "select id, organization_id, source_type, source_id, target_type, target_id, created_at
         from related_items
         where (source_type = $1 and source_id = $2) or (target_type = $1 and target_id = $2)
         order by created_at, id",
        of.kind.as_str(),
        of.id,
    )
    .fetch_all(ex)
    .await?;
    rows.into_iter()
        .map(|r| {
            Ok(Link {
                id: r.id,
                organization_id: OrganizationId::from_uuid(r.organization_id),
                source: item(&r.source_type, r.source_id)?,
                target: item(&r.target_type, r.target_id)?,
                created_at: r.created_at,
            })
        })
        .collect()
}

pub async fn get<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<Link, Error> {
    let r = sqlx::query!(
        "select id, organization_id, source_type, source_id, target_type, target_id, created_at
         from related_items where id = $1",
        id
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    Ok(Link {
        id: r.id,
        organization_id: OrganizationId::from_uuid(r.organization_id),
        source: item(&r.source_type, r.source_id)?,
        target: item(&r.target_type, r.target_id)?,
        created_at: r.created_at,
    })
}

pub async fn delete<'e>(ex: impl PgExecutor<'e>, id: Uuid) -> Result<(), Error> {
    let done = sqlx::query!("delete from related_items where id = $1", id)
        .execute(ex)
        .await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}
