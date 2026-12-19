// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! An organization's home page: its Quick Notes, what its users opened and
//! changed lately, and who did what.

use model::{OffsetDateTime, OrganizationId, UserId};
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::{Error, passwords::Viewer};

/// The longest Quick Notes, in characters.
pub const QUICK_NOTES_MAX: usize = 20_000;

/// The organization's Quick Notes, in Markdown; empty without any.
pub async fn quick_notes<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
) -> Result<String, Error> {
    sqlx::query_scalar!(
        "select quick_notes from organizations where id = $1",
        organization.as_uuid()
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)
}

/// Replaces the organization's Quick Notes; whether they changed.
pub async fn set_quick_notes<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
    notes: &str,
) -> Result<bool, Error> {
    if notes.chars().count() > QUICK_NOTES_MAX {
        return Err(Error::Invalid("at most 20,000 characters"));
    }
    let done = sqlx::query!(
        "update organizations set quick_notes = $2 where id = $1 and quick_notes <> $2",
        organization.as_uuid(),
        notes,
    )
    .execute(ex)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// A kind of item whose opening is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewedKind {
    Password,
    Document,
}

impl ViewedKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Password => "password",
            Self::Document => "document",
        }
    }

    fn parse(s: &str) -> Result<Self, Error> {
        match s {
            "password" => Ok(Self::Password),
            "document" => Ok(Self::Document),
            other => Err(Error::Corrupt(format!("unknown item type {other:?}"))),
        }
    }
}

/// Notes that `user` opened an item. Within half an hour of the last time it
/// only moves the item up their recent ones; after that it counts again.
pub async fn record_view<'e>(
    ex: impl PgExecutor<'e>,
    user: UserId,
    kind: ViewedKind,
    item: Uuid,
    organization: OrganizationId,
) -> Result<(), Error> {
    sqlx::query!(
        "insert into item_views (user_id, item_type, item_id, organization_id)
         values ($1, $2, $3, $4)
         on conflict (user_id, item_type, item_id) do update set
             views = item_views.views
                 + case when item_views.viewed_at < now() - interval '30 minutes'
                        then 1 else 0 end,
             viewed_at = now()",
        user.as_uuid(),
        kind.as_str(),
        item,
        organization.as_uuid(),
    )
    .execute(ex)
    .await?;
    Ok(())
}

/// What the home page may show the viewer: their passwords, as
/// [`Viewer`] sees them, and documents, each only when they may read them.
#[derive(Debug, Clone, Copy)]
pub struct Scope {
    pub viewer: Viewer,
    pub passwords: bool,
    pub documents: bool,
}

/// A password or document in one of the home page's lists.
#[derive(Debug, Clone)]
pub struct HomeItem {
    pub kind: ViewedKind,
    pub id: Uuid,
    pub short_id: i64,
    pub name: String,
}

fn item(kind: &str, id: Uuid, short_id: i64, name: String) -> Result<HomeItem, Error> {
    Ok(HomeItem {
        kind: ViewedKind::parse(kind)?,
        id,
        short_id,
        name,
    })
}

// Each query below starts from the same items: the organization's passwords
// the viewer may see and its documents, archived ones left out. sqlx wants
// each query whole, so the list is spelled out in each.

/// What the viewer opened lately, newest first.
pub async fn recently_viewed<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
    scope: Scope,
    limit: i64,
) -> Result<Vec<HomeItem>, Error> {
    let rows = sqlx::query!(
        r#"with items as (
               select 'password' as kind, p.id, p.short_id, p.name
               from passwords p
               where $4 and p.organization_id = $1 and p.archived_at is null
                 and ($3 or p.access = 'organization' or p.created_by = $2
                      or (p.access = 'specific'
                          and (exists (select 1 from password_access_users au
                                       where au.password_id = p.id and au.user_id = $2)
                               or exists (select 1 from password_access_groups ag
                                          join group_members gm on gm.group_id = ag.group_id
                                          where ag.password_id = p.id and gm.user_id = $2))))
               union all
               select 'document', d.id, d.short_id, d.name
               from documents d
               where $5 and d.organization_id = $1 and d.archived_at is null
                 and document_visible(d, $2, $3)
           )
           select i.kind as "kind!", i.id as "id!", i.short_id as "short_id!", i.name as "name!"
           from items i
           join item_views v on v.item_type = i.kind and v.item_id = i.id and v.user_id = $2
           order by v.viewed_at desc, i.id
           limit $6"#,
        organization.as_uuid(),
        scope.viewer.user.as_uuid(),
        scope.viewer.admin,
        scope.passwords,
        scope.documents,
        limit,
    )
    .fetch_all(ex)
    .await?;
    rows.into_iter()
        .map(|r| item(&r.kind, r.id, r.short_id, r.name))
        .collect()
}

/// What was changed (or made) lately, newest first.
pub async fn recently_updated<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
    scope: Scope,
    limit: i64,
) -> Result<Vec<HomeItem>, Error> {
    let rows = sqlx::query!(
        r#"with items as (
               select 'password' as kind, p.id, p.short_id, p.name, p.updated_at as changed_at
               from passwords p
               where $4 and p.organization_id = $1 and p.archived_at is null
                 and ($3 or p.access = 'organization' or p.created_by = $2
                      or (p.access = 'specific'
                          and (exists (select 1 from password_access_users au
                                       where au.password_id = p.id and au.user_id = $2)
                               or exists (select 1 from password_access_groups ag
                                          join group_members gm on gm.group_id = ag.group_id
                                          where ag.password_id = p.id and gm.user_id = $2))))
               union all
               select 'document', d.id, d.short_id, d.name, coalesce(d.updated_at, d.created_at)
               from documents d
               where $5 and d.organization_id = $1 and d.archived_at is null
                 and document_visible(d, $2, $3)
           )
           select kind as "kind!", id as "id!", short_id as "short_id!", name as "name!"
           from items
           order by changed_at desc, id
           limit $6"#,
        organization.as_uuid(),
        scope.viewer.user.as_uuid(),
        scope.viewer.admin,
        scope.passwords,
        scope.documents,
        limit,
    )
    .fetch_all(ex)
    .await?;
    rows.into_iter()
        .map(|r| item(&r.kind, r.id, r.short_id, r.name))
        .collect()
}

/// The passwords opened most, by everyone together.
pub async fn popular_passwords<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
    viewer: Viewer,
    limit: i64,
) -> Result<Vec<HomeItem>, Error> {
    let rows = sqlx::query!(
        r#"select p.id, p.short_id, p.name
           from passwords p
           join (select item_id, sum(views) as views from item_views
                 where organization_id = $1 and item_type = 'password'
                 group by item_id) v on v.item_id = p.id
           where p.organization_id = $1 and p.archived_at is null
             and ($3 or p.access = 'organization' or p.created_by = $2
                  or (p.access = 'specific'
                      and (exists (select 1 from password_access_users au
                                   where au.password_id = p.id and au.user_id = $2)
                           or exists (select 1 from password_access_groups ag
                                      join group_members gm on gm.group_id = ag.group_id
                                      where ag.password_id = p.id and gm.user_id = $2))))
           order by v.views desc, lower(p.name), p.id
           limit $4"#,
        organization.as_uuid(),
        viewer.user.as_uuid(),
        viewer.admin,
        limit,
    )
    .fetch_all(ex)
    .await?;
    rows.into_iter()
        .map(|r| item("password", r.id, r.short_id, r.name))
        .collect()
}

/// How many passwords the viewer may see have each strength, weakest first,
/// and how many there are in all, those without a value included.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Strengths {
    pub counts: [i64; 5],
    pub total: i64,
}

pub async fn strengths<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
    viewer: Viewer,
) -> Result<Strengths, Error> {
    let rows = sqlx::query!(
        r#"select p.strength, count(*) as "count!"
           from passwords p
           where p.organization_id = $1 and p.archived_at is null
             and ($3 or p.access = 'organization' or p.created_by = $2
                  or (p.access = 'specific'
                      and (exists (select 1 from password_access_users au
                                   where au.password_id = p.id and au.user_id = $2)
                           or exists (select 1 from password_access_groups ag
                                      join group_members gm on gm.group_id = ag.group_id
                                      where ag.password_id = p.id and gm.user_id = $2))))
           group by p.strength"#,
        organization.as_uuid(),
        viewer.user.as_uuid(),
        viewer.admin,
    )
    .fetch_all(ex)
    .await?;
    let mut out = Strengths::default();
    for r in rows {
        out.total += r.count;
        if let Some(s) = r.strength {
            let slot = usize::try_from(s)
                .ok()
                .and_then(|i| out.counts.get_mut(i))
                .ok_or_else(|| Error::Corrupt("bad strength".into()))?;
            *slot += r.count;
        }
    }
    Ok(out)
}

/// Passwords and documents nobody has opened, and those not changed in a
/// year.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Health {
    pub not_viewed: i64,
    pub stale: i64,
}

pub async fn health<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
    scope: Scope,
) -> Result<Health, Error> {
    let r = sqlx::query!(
        r#"with items as (
               select 'password' as kind, p.id, p.updated_at as changed_at
               from passwords p
               where $4 and p.organization_id = $1 and p.archived_at is null
                 and ($3 or p.access = 'organization' or p.created_by = $2
                      or (p.access = 'specific'
                          and (exists (select 1 from password_access_users au
                                       where au.password_id = p.id and au.user_id = $2)
                               or exists (select 1 from password_access_groups ag
                                          join group_members gm on gm.group_id = ag.group_id
                                          where ag.password_id = p.id and gm.user_id = $2))))
               union all
               select 'document', d.id, coalesce(d.updated_at, d.created_at)
               from documents d
               where $5 and d.organization_id = $1 and d.archived_at is null
                 and document_visible(d, $2, $3)
           )
           select count(*) filter (where not exists (
                      select 1 from item_views v
                      where v.organization_id = $1 and v.item_type = i.kind and v.item_id = i.id))
                      as "not_viewed!",
                  count(*) filter (where i.changed_at < now() - interval '1 year') as "stale!"
           from items i"#,
        organization.as_uuid(),
        scope.viewer.user.as_uuid(),
        scope.viewer.admin,
        scope.passwords,
        scope.documents,
    )
    .fetch_one(ex)
    .await?;
    Ok(Health {
        not_viewed: r.not_viewed,
        stale: r.stale,
    })
}

/// The organization's locations, archived ones left out: the primary one
/// first, then by name.
pub async fn locations<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
    limit: i64,
) -> Result<Vec<(Uuid, String)>, Error> {
    let rows = sqlx::query!(
        "select id, name from organization_locations
         where organization_id = $1 and archived_at is null
         order by is_primary desc, lower(name), id
         limit $2",
        organization.as_uuid(),
        limit,
    )
    .fetch_all(ex)
    .await?;
    Ok(rows.into_iter().map(|r| (r.id, r.name)).collect())
}

/// The audit actions the activity feed shows: changes to the organization's
/// passwords, documents and itself.
pub const ACTIVITY_ACTIONS: &[&str] = &[
    "password.create",
    "password.update",
    "password.archive",
    "password.restore",
    "password.restore_version",
    "document.create",
    "document.update",
    "document.archive",
    "document.restore",
    "document.publish",
    "document.revision_restore",
    "organization.create",
    "organization.update",
    "organization.quick_notes_update",
];

/// One change in the activity feed.
#[derive(Debug, Clone)]
pub struct Activity {
    pub id: Uuid,
    pub at: OffsetDateTime,
    pub action: String,
    pub actor_id: Option<UserId>,
    /// The actor's name, or their email without one.
    pub actor_name: Option<String>,
    pub actor_avatar_updated_at: Option<OffsetDateTime>,
    /// The password or document changed, as it is now; `None` for the
    /// organization itself.
    pub item: Option<HomeItem>,
}

/// The organization's latest changes, newest first: only those to items the
/// viewer may see.
pub async fn activity<'e>(
    ex: impl PgExecutor<'e>,
    organization: OrganizationId,
    scope: Scope,
    limit: i64,
) -> Result<Vec<Activity>, Error> {
    let actions: Vec<String> = ACTIVITY_ACTIONS.iter().map(|a| (*a).to_owned()).collect();
    let rows = sqlx::query!(
        r#"select a.id, a.at, a.action, a.resource_type, a.actor_id,
                  coalesce(nullif(btrim(coalesce(u.first_name, '') || ' ' || coalesce(u.last_name, '')), ''),
                           u.email) as actor_name,
                  av.updated_at as "avatar_updated_at?",
                  coalesce(p.id, d.id) as item_id,
                  coalesce(p.short_id, d.short_id) as item_short_id,
                  coalesce(p.name, d.name) as item_name
           from audit_log a
           left join users u on u.id = a.actor_id
           left join user_avatars av on av.user_id = a.actor_id
           left join passwords p on a.resource_type = 'password' and p.id = a.resource_id
           left join documents d on a.resource_type = 'document' and d.id = a.resource_id
           where a.organization_id = $1 and a.action = any($7)
             and (a.resource_type <> 'password'
                  or ($4 and p.id is not null
                      and ($3 or p.access = 'organization' or p.created_by = $2
                           or (p.access = 'specific'
                               and (exists (select 1 from password_access_users au
                                            where au.password_id = p.id and au.user_id = $2)
                                    or exists (select 1 from password_access_groups ag
                                               join group_members gm on gm.group_id = ag.group_id
                                               where ag.password_id = p.id and gm.user_id = $2))))))
             and (a.resource_type <> 'document'
                  or ($5 and d.id is not null and document_visible(d, $2, $3)))
           order by a.at desc, a.id desc
           limit $6"#,
        organization.as_uuid(),
        scope.viewer.user.as_uuid(),
        scope.viewer.admin,
        scope.passwords,
        scope.documents,
        limit,
        &actions,
    )
    .fetch_all(ex)
    .await?;
    rows.into_iter()
        .map(|r| {
            let item = match (r.item_id, r.item_short_id, r.item_name) {
                (Some(id), Some(short_id), Some(name)) => {
                    Some(item(&r.resource_type, id, short_id, name)?)
                }
                _ => None,
            };
            Ok(Activity {
                id: r.id,
                at: r.at,
                action: r.action,
                actor_id: r.actor_id.map(UserId::from_uuid),
                actor_name: r.actor_name,
                actor_avatar_updated_at: r.avatar_updated_at,
                item,
            })
        })
        .collect()
}
