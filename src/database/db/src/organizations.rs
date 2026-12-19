// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Client organizations, their types, statuses, logos and locations, and each
//! user's favorites and recently opened organizations.

use model::{
    Address, Avatar, ImageFormat, Location, LocationId, NewOrganization, OffsetDateTime,
    Organization, OrganizationId, OrganizationLabel, OrganizationStatus, OrganizationStatusId,
    OrganizationType, OrganizationTypeId, UserId,
};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::{Error, users::unknown};

/// How many recently opened organizations are kept and shown per user.
pub const RECENT_LIMIT: i64 = 10;

/// Builds an [`Organization`] from a query record with its columns.
macro_rules! to_org {
    ($r:expr) => {
        Organization {
            id: OrganizationId::from_uuid($r.id),
            short_id: $r.short_id,
            name: $r.name,
            short_name: $r.short_name,
            type_id: $r.type_id.map(OrganizationTypeId::from_uuid),
            status_id: $r.status_id.map(OrganizationStatusId::from_uuid),
            description: $r.description,
            logo_updated_at: $r.logo_updated_at,
            created_at: $r.created_at,
            updated_at: $r.updated_at,
            archived_at: $r.archived_at,
        }
    };
}

/// An organization as one user sees it in a list: with the names of its type
/// and status, and whether it is one of the user's favorites.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrganizationRow {
    pub organization: Organization,
    pub type_name: Option<String>,
    pub status_name: Option<String>,
    pub favorite: bool,
}

macro_rules! to_row {
    ($r:expr) => {
        OrganizationRow {
            type_name: $r.type_name,
            status_name: $r.status_name,
            favorite: $r.favorite,
            organization: to_org!($r),
        }
    };
}

/// An unknown type or status is `Invalid`.
fn label_error(e: sqlx::Error) -> Error {
    match &e {
        sqlx::Error::Database(d) if d.is_foreign_key_violation() => match d.constraint() {
            Some(c) if c.contains("status") => Error::Invalid("unknown status"),
            _ => Error::Invalid("unknown type"),
        },
        _ => Error::from(e),
    }
}

/// Creates an organization. Fails with `Invalid` if its type or status does
/// not exist.
pub async fn create(conn: &mut PgConnection, new: &NewOrganization) -> Result<Organization, Error> {
    let id = OrganizationId::new();
    sqlx::query!(
        r#"insert into organizations (id, name, short_name, type_id, status_id, description)
           values ($1, $2, $3, $4, $5, $6)"#,
        id.as_uuid(),
        new.name,
        new.short_name,
        new.type_id.map(|t| t.as_uuid()),
        new.status_id.map(|s| s.as_uuid()),
        new.description,
    )
    .execute(&mut *conn)
    .await
    .map_err(label_error)?;
    get(conn, id).await
}

pub async fn get<'e>(ex: impl PgExecutor<'e>, id: OrganizationId) -> Result<Organization, Error> {
    let r = sqlx::query!(
        r#"select o.id, o.short_id, o.name, o.short_name, o.type_id, o.status_id, o.description,
                  l.updated_at as "logo_updated_at?", o.created_at, o.updated_at, o.archived_at
           from organizations o
           left join organization_logos l on l.organization_id = o.id
           where o.id = $1"#,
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
        r#"select o.id, o.short_id, o.name, o.short_name, o.type_id, o.status_id, o.description,
                  l.updated_at as "logo_updated_at?", o.created_at, o.updated_at, o.archived_at
           from organizations o
           left join organization_logos l on l.organization_id = o.id
           where o.id = $1
           for update of o"#,
        id.as_uuid(),
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    Ok(to_org!(r))
}

/// The id of the organization with this short id.
pub async fn id_for_short_id<'e>(
    ex: impl PgExecutor<'e>,
    short_id: i64,
) -> Result<OrganizationId, Error> {
    let r = sqlx::query!("select id from organizations where short_id = $1", short_id)
        .fetch_optional(ex)
        .await?
        .ok_or(Error::NotFound)?;
    Ok(OrganizationId::from_uuid(r.id))
}

/// One organization as `viewer` sees it in a list.
pub async fn row<'e>(
    ex: impl PgExecutor<'e>,
    id: OrganizationId,
    viewer: UserId,
) -> Result<OrganizationRow, Error> {
    let r = sqlx::query!(
        r#"select o.id, o.short_id, o.name, o.short_name, o.type_id, o.status_id, o.description,
                  l.updated_at as "logo_updated_at?", o.created_at, o.updated_at, o.archived_at,
                  t.name as "type_name?", s.name as "status_name?",
                  exists (select 1 from organization_favorites f
                          where f.organization_id = o.id and f.user_id = $2) as "favorite!"
           from organizations o
           left join organization_logos l on l.organization_id = o.id
           left join organization_types t on t.id = o.type_id
           left join organization_statuses s on s.id = o.status_id
           where o.id = $1"#,
        id.as_uuid(),
        viewer.as_uuid(),
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    Ok(to_row!(r))
}

/// The column a list is sorted by. Ties go by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sort {
    #[default]
    Name,
    Type,
    Status,
    /// Favorites first (or last, descending).
    Favorite,
}

impl Sort {
    fn as_str(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Type => "type",
            Self::Status => "status",
            Self::Favorite => "favorite",
        }
    }
}

/// What to list: a page of the organizations `viewer` can access.
#[derive(Debug, Clone)]
pub struct ListQuery<'a> {
    pub viewer: UserId,
    /// Only these organizations; `None` for all of them.
    pub only: Option<&'a [OrganizationId]>,
    /// Words that must each appear in the name, short name, type or status.
    pub search: &'a str,
    pub sort: Sort,
    pub descending: bool,
    pub include_archived: bool,
    pub offset: i64,
    pub limit: i64,
}

/// A page of organizations, with how many match the search and how many there
/// are without it.
#[derive(Debug, Clone)]
pub struct ListPage {
    pub rows: Vec<OrganizationRow>,
    pub matching: i64,
    pub total: i64,
}

/// `%word%` patterns for ILIKE, with the wildcards in the words escaped.
fn patterns(search: &str) -> Vec<String> {
    search
        .split_whitespace()
        .map(|w| {
            let escaped = w
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            format!("%{escaped}%")
        })
        .collect()
}

pub async fn list(conn: &mut PgConnection, q: &ListQuery<'_>) -> Result<ListPage, Error> {
    let only: Option<Vec<Uuid>> = q.only.map(|o| o.iter().map(|id| id.as_uuid()).collect());
    let words = patterns(q.search);
    let rows = sqlx::query!(
        r#"select o.id, o.short_id, o.name, o.short_name, o.type_id, o.status_id, o.description,
                  l.updated_at as "logo_updated_at?", o.created_at, o.updated_at, o.archived_at,
                  t.name as "type_name?", s.name as "status_name?",
                  (f.user_id is not null) as "favorite!"
           from organizations o
           left join organization_logos l on l.organization_id = o.id
           left join organization_types t on t.id = o.type_id
           left join organization_statuses s on s.id = o.status_id
           left join organization_favorites f on f.organization_id = o.id and f.user_id = $1
           where ($2 or o.archived_at is null)
             and ($3::uuid[] is null or o.id = any($3))
             and not exists (
                 select 1 from unnest($4::text[]) w
                 where not (o.name ilike w or coalesce(o.short_name, '') ilike w
                            or coalesce(t.name, '') ilike w or coalesce(s.name, '') ilike w))
           order by
             case when $5 = 'type' and not $6 then lower(t.name) end asc nulls last,
             case when $5 = 'type' and $6 then lower(t.name) end desc nulls last,
             case when $5 = 'status' and not $6 then lower(s.name) end asc nulls last,
             case when $5 = 'status' and $6 then lower(s.name) end desc nulls last,
             case when $5 = 'favorite' and not $6 then f.user_id is null end asc,
             case when $5 = 'favorite' and $6 then f.user_id is null end desc,
             case when $6 and $5 = 'name' then lower(o.name) end desc,
             lower(o.name) asc,
             o.id
           offset $7 limit $8"#,
        q.viewer.as_uuid(),
        q.include_archived,
        only.as_deref(),
        &words,
        q.sort.as_str(),
        q.descending,
        q.offset,
        q.limit,
    )
    .fetch_all(&mut *conn)
    .await?;

    let counts = sqlx::query!(
        r#"select count(*) as "total!",
                  count(*) filter (where not exists (
                      select 1 from unnest($3::text[]) w
                      where not (o.name ilike w or coalesce(o.short_name, '') ilike w
                                 or coalesce(t.name, '') ilike w or coalesce(s.name, '') ilike w)
                  )) as "matching!"
           from organizations o
           left join organization_types t on t.id = o.type_id
           left join organization_statuses s on s.id = o.status_id
           where ($1 or o.archived_at is null)
             and ($2::uuid[] is null or o.id = any($2))"#,
        q.include_archived,
        only.as_deref(),
        &words,
    )
    .fetch_one(&mut *conn)
    .await?;

    Ok(ListPage {
        rows: rows.into_iter().map(|r| to_row!(r)).collect(),
        matching: counts.matching,
        total: counts.total,
    })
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

/// Stores the editable fields of `org`. Fails with `Invalid` if its type or
/// status does not exist.
pub async fn update(conn: &mut PgConnection, org: &Organization) -> Result<Organization, Error> {
    let done = sqlx::query!(
        r#"update organizations
           set name = $2, short_name = $3, type_id = $4, status_id = $5, description = $6
           where id = $1"#,
        org.id.as_uuid(),
        org.name,
        org.short_name,
        org.type_id.map(|t| t.as_uuid()),
        org.status_id.map(|s| s.as_uuid()),
        org.description,
    )
    .execute(&mut *conn)
    .await
    .map_err(label_error)?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    get(conn, org.id).await
}

/// Marks an organization archived. Archived organizations are kept forever.
pub async fn archive(conn: &mut PgConnection, id: OrganizationId) -> Result<Organization, Error> {
    let done = sqlx::query!(
        "update organizations set archived_at = now() where id = $1 and archived_at is null",
        id.as_uuid(),
    )
    .execute(&mut *conn)
    .await?;
    if done.rows_affected() == 0 {
        return Err(Error::Conflict("the organization is already archived"));
    }
    get(conn, id).await
}

// Types and statuses.

/// Which list of labels: organization types or organization statuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelKind {
    Type,
    Status,
}

/// An organization type or status still offered, with how many organizations
/// that are not archived have it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub id: Uuid,
    pub name: String,
    pub organization_count: i64,
}

/// The types or statuses still offered, by name.
pub async fn labels<'e>(ex: impl PgExecutor<'e>, kind: LabelKind) -> Result<Vec<Label>, Error> {
    let rows = match kind {
        LabelKind::Type => {
            sqlx::query_as!(
                Label,
                r#"select t.id, t.name,
                          (select count(*) from organizations o
                           where o.type_id = t.id and o.archived_at is null) as "organization_count!"
                   from organization_types t
                   where t.archived_at is null
                   order by lower(t.name)"#
            )
            .fetch_all(ex)
            .await?
        }
        LabelKind::Status => {
            sqlx::query_as!(
                Label,
                r#"select s.id, s.name,
                          (select count(*) from organizations o
                           where o.status_id = s.id and o.archived_at is null) as "organization_count!"
                   from organization_statuses s
                   where s.archived_at is null
                   order by lower(s.name)"#
            )
            .fetch_all(ex)
            .await?
        }
    };
    Ok(rows)
}

/// The organization types still offered, by name.
pub async fn types<'e>(ex: impl PgExecutor<'e>) -> Result<Vec<OrganizationType>, Error> {
    Ok(labels(ex, LabelKind::Type)
        .await?
        .into_iter()
        .map(|l| OrganizationLabel {
            id: OrganizationTypeId::from_uuid(l.id),
            name: l.name,
        })
        .collect())
}

/// The organization statuses still offered, by name.
pub async fn statuses<'e>(ex: impl PgExecutor<'e>) -> Result<Vec<OrganizationStatus>, Error> {
    Ok(labels(ex, LabelKind::Status)
        .await?
        .into_iter()
        .map(|l| OrganizationLabel {
            id: OrganizationStatusId::from_uuid(l.id),
            name: l.name,
        })
        .collect())
}

/// A taken name is `Conflict`.
fn name_taken(e: sqlx::Error) -> Error {
    match &e {
        sqlx::Error::Database(d)
            if d.is_unique_violation()
                && matches!(
                    d.constraint(),
                    Some("organization_types_name_key" | "organization_statuses_name_key")
                ) =>
        {
            Error::Conflict("the name is taken")
        }
        _ => Error::from(e),
    }
}

/// Adds a type or status. `name` must already be checked; a name taken by one
/// still offered is `Conflict`.
pub async fn create_label<'e>(
    ex: impl PgExecutor<'e>,
    kind: LabelKind,
    name: &str,
) -> Result<Label, Error> {
    let id = Uuid::now_v7();
    match kind {
        LabelKind::Type => {
            sqlx::query!(
                "insert into organization_types (id, name) values ($1, $2)",
                id,
                name
            )
            .execute(ex)
            .await
        }
        LabelKind::Status => {
            sqlx::query!(
                "insert into organization_statuses (id, name) values ($1, $2)",
                id,
                name
            )
            .execute(ex)
            .await
        }
    }
    .map_err(name_taken)?;
    Ok(Label {
        id,
        name: name.to_owned(),
        organization_count: 0,
    })
}

/// Adds a type. `name` must already be checked; a taken name is `Conflict`.
pub async fn create_type<'e>(
    ex: impl PgExecutor<'e>,
    name: &str,
) -> Result<OrganizationType, Error> {
    let l = create_label(ex, LabelKind::Type, name).await?;
    Ok(OrganizationLabel {
        id: OrganizationTypeId::from_uuid(l.id),
        name: l.name,
    })
}

/// Adds a status. `name` must already be checked; a taken name is `Conflict`.
pub async fn create_status<'e>(
    ex: impl PgExecutor<'e>,
    name: &str,
) -> Result<OrganizationStatus, Error> {
    let l = create_label(ex, LabelKind::Status, name).await?;
    Ok(OrganizationLabel {
        id: OrganizationStatusId::from_uuid(l.id),
        name: l.name,
    })
}

/// The name of a type or status still offered, locked for a change.
async fn label_name_for_update(
    conn: &mut PgConnection,
    kind: LabelKind,
    id: Uuid,
) -> Result<String, Error> {
    let name = match kind {
        LabelKind::Type => {
            sqlx::query_scalar!(
                "select name from organization_types where id = $1 and archived_at is null for update",
                id
            )
            .fetch_optional(&mut *conn)
            .await?
        }
        LabelKind::Status => {
            sqlx::query_scalar!(
                "select name from organization_statuses where id = $1 and archived_at is null for update",
                id
            )
            .fetch_optional(&mut *conn)
            .await?
        }
    };
    name.ok_or(Error::NotFound)
}

/// Renames a type or status still offered; returns its old name. `name` must
/// already be checked. An archived or unknown one is `NotFound`; a name taken
/// by another is `Conflict`.
pub async fn rename_label(
    conn: &mut PgConnection,
    kind: LabelKind,
    id: Uuid,
    name: &str,
) -> Result<String, Error> {
    let old = label_name_for_update(conn, kind, id).await?;
    match kind {
        LabelKind::Type => {
            sqlx::query!(
                "update organization_types set name = $2 where id = $1",
                id,
                name
            )
            .execute(&mut *conn)
            .await
        }
        LabelKind::Status => {
            sqlx::query!(
                "update organization_statuses set name = $2 where id = $1",
                id,
                name
            )
            .execute(&mut *conn)
            .await
        }
    }
    .map_err(name_taken)?;
    Ok(old)
}

/// Archives a type or status: it is no longer offered, and organizations that
/// have it keep it. Returns its name. An archived or unknown one is `NotFound`.
pub async fn archive_label(
    conn: &mut PgConnection,
    kind: LabelKind,
    id: Uuid,
) -> Result<String, Error> {
    let name = label_name_for_update(conn, kind, id).await?;
    match kind {
        LabelKind::Type => {
            sqlx::query!(
                "update organization_types set archived_at = now() where id = $1",
                id
            )
            .execute(&mut *conn)
            .await?
        }
        LabelKind::Status => {
            sqlx::query!(
                "update organization_statuses set archived_at = now() where id = $1",
                id
            )
            .execute(&mut *conn)
            .await?
        }
    };
    Ok(name)
}

/// Fails with `Invalid` unless the given type and status exist and are still
/// offered. `None` is not checked.
pub async fn check_offered(
    conn: &mut PgConnection,
    type_id: Option<OrganizationTypeId>,
    status_id: Option<OrganizationStatusId>,
) -> Result<(), Error> {
    if let Some(t) = type_id {
        let offered = sqlx::query_scalar!(
            r#"select exists (select 1 from organization_types
                              where id = $1 and archived_at is null) as "offered!""#,
            t.as_uuid()
        )
        .fetch_one(&mut *conn)
        .await?;
        if !offered {
            return Err(Error::Invalid("unknown type"));
        }
    }
    if let Some(s) = status_id {
        let offered = sqlx::query_scalar!(
            r#"select exists (select 1 from organization_statuses
                              where id = $1 and archived_at is null) as "offered!""#,
            s.as_uuid()
        )
        .fetch_one(&mut *conn)
        .await?;
        if !offered {
            return Err(Error::Invalid("unknown status"));
        }
    }
    Ok(())
}

// Logos.

/// A stored logo.
#[derive(Debug, Clone)]
pub struct StoredLogo {
    pub format: ImageFormat,
    pub data: Vec<u8>,
}

pub async fn logo<'e>(
    ex: impl PgExecutor<'e>,
    id: OrganizationId,
) -> Result<Option<StoredLogo>, Error> {
    let row = sqlx::query!(
        "select content_type, data from organization_logos where organization_id = $1",
        id.as_uuid(),
    )
    .fetch_optional(ex)
    .await?;
    row.map(|r| {
        Ok(StoredLogo {
            format: ImageFormat::from_content_type(&r.content_type)
                .ok_or_else(|| Error::Corrupt(format!("logo type {}", r.content_type)))?,
            data: r.data,
        })
    })
    .transpose()
}

/// Sets or replaces the logo and returns when it was set. A logo follows the
/// rules of a profile picture.
pub async fn set_logo<'e>(
    ex: impl PgExecutor<'e>,
    id: OrganizationId,
    logo: &Avatar,
) -> Result<OffsetDateTime, Error> {
    let row = sqlx::query!(
        r#"insert into organization_logos (organization_id, content_type, data)
           values ($1, $2, $3)
           on conflict (organization_id) do update
               set content_type = excluded.content_type,
                   data = excluded.data,
                   updated_at = greatest(now(), organization_logos.updated_at + interval '1 millisecond')
           returning updated_at"#,
        id.as_uuid(),
        logo.format().content_type(),
        logo.data(),
    )
    .fetch_one(ex)
    .await?;
    Ok(row.updated_at)
}

/// Removes the logo. Returns whether there was one.
pub async fn remove_logo<'e>(ex: impl PgExecutor<'e>, id: OrganizationId) -> Result<bool, Error> {
    let done = sqlx::query!(
        "delete from organization_logos where organization_id = $1",
        id.as_uuid()
    )
    .execute(ex)
    .await?;
    Ok(done.rows_affected() > 0)
}

// Locations.

/// The organization's primary location, if it has one.
pub async fn primary_location<'e>(
    ex: impl PgExecutor<'e>,
    id: OrganizationId,
) -> Result<Option<Location>, Error> {
    let row = sqlx::query!(
        r#"select id, name, address_1, address_2, city, region, postal_code, country
           from organization_locations
           where organization_id = $1 and is_primary and archived_at is null"#,
        id.as_uuid(),
    )
    .fetch_optional(ex)
    .await?;
    Ok(row.map(|r| Location {
        id: LocationId::from_uuid(r.id),
        organization_id: id,
        is_primary: true,
        address: Address {
            name: r.name,
            address_1: r.address_1,
            address_2: r.address_2,
            city: r.city,
            region: r.region,
            postal_code: r.postal_code,
            country: r.country,
        },
    }))
}

/// Sets the primary location's address, creating the location if the
/// organization has none.
pub async fn set_primary_location(
    conn: &mut PgConnection,
    id: OrganizationId,
    address: &Address,
) -> Result<Location, Error> {
    let existing = primary_location(&mut *conn, id).await?;
    let location_id = match existing {
        Some(l) => {
            sqlx::query!(
                r#"update organization_locations
                   set name = $2, address_1 = $3, address_2 = $4, city = $5, region = $6,
                       postal_code = $7, country = $8
                   where id = $1"#,
                l.id.as_uuid(),
                address.name,
                address.address_1,
                address.address_2,
                address.city,
                address.region,
                address.postal_code,
                address.country,
            )
            .execute(&mut *conn)
            .await?;
            l.id
        }
        None => {
            let new = LocationId::new();
            sqlx::query!(
                r#"insert into organization_locations
                     (id, organization_id, name, address_1, address_2, city, region,
                      postal_code, country, is_primary)
                   values ($1, $2, $3, $4, $5, $6, $7, $8, $9, true)"#,
                new.as_uuid(),
                id.as_uuid(),
                address.name,
                address.address_1,
                address.address_2,
                address.city,
                address.region,
                address.postal_code,
                address.country,
            )
            .execute(&mut *conn)
            .await?;
            new
        }
    };
    Ok(Location {
        id: location_id,
        organization_id: id,
        is_primary: true,
        address: address.clone(),
    })
}

// Favorites and recents.

/// Adds or removes a favorite. Returns whether anything changed.
pub async fn set_favorite<'e>(
    ex: impl PgExecutor<'e>,
    user: UserId,
    id: OrganizationId,
    favorite: bool,
) -> Result<bool, Error> {
    let done = if favorite {
        sqlx::query!(
            "insert into organization_favorites (user_id, organization_id) values ($1, $2)
             on conflict do nothing",
            user.as_uuid(),
            id.as_uuid(),
        )
        .execute(ex)
        .await
        .map_err(unknown("unknown organization"))?
    } else {
        sqlx::query!(
            "delete from organization_favorites where user_id = $1 and organization_id = $2",
            user.as_uuid(),
            id.as_uuid(),
        )
        .execute(ex)
        .await?
    };
    Ok(done.rows_affected() > 0)
}

/// Notes that `user` opened the organization, keeping only their
/// [`RECENT_LIMIT`] latest.
pub async fn record_visit(
    conn: &mut PgConnection,
    user: UserId,
    id: OrganizationId,
) -> Result<(), Error> {
    sqlx::query!(
        "insert into organization_visits (user_id, organization_id) values ($1, $2)
         on conflict (user_id, organization_id)
             do update set visited_at = greatest(now(), organization_visits.visited_at)",
        user.as_uuid(),
        id.as_uuid(),
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "delete from organization_visits where user_id = $1 and organization_id not in (
             select organization_id from organization_visits
             where user_id = $1 order by visited_at desc limit $2)",
        user.as_uuid(),
        RECENT_LIMIT,
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// An organization in a user's recents or favorites.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortcut {
    pub id: OrganizationId,
    pub short_id: i64,
    pub name: String,
    pub logo_updated_at: Option<OffsetDateTime>,
}

/// The user's recently opened organizations, newest first, and favorites, by
/// name; only those they can access and not archived.
pub async fn shortcuts(
    conn: &mut PgConnection,
    user: UserId,
    only: Option<&[OrganizationId]>,
) -> Result<(Vec<Shortcut>, Vec<Shortcut>), Error> {
    let only: Option<Vec<Uuid>> = only.map(|o| o.iter().map(|id| id.as_uuid()).collect());
    let recents = sqlx::query!(
        r#"select o.id, o.short_id, o.name, l.updated_at as "logo_updated_at?"
           from organization_visits v
           join organizations o on o.id = v.organization_id
           left join organization_logos l on l.organization_id = o.id
           where v.user_id = $1 and o.archived_at is null
             and ($2::uuid[] is null or o.id = any($2))
           order by v.visited_at desc
           limit $3"#,
        user.as_uuid(),
        only.as_deref(),
        RECENT_LIMIT,
    )
    .fetch_all(&mut *conn)
    .await?;
    let favorites = sqlx::query!(
        r#"select o.id, o.short_id, o.name, l.updated_at as "logo_updated_at?"
           from organization_favorites f
           join organizations o on o.id = f.organization_id
           left join organization_logos l on l.organization_id = o.id
           where f.user_id = $1 and o.archived_at is null
             and ($2::uuid[] is null or o.id = any($2))
           order by lower(o.name), o.id"#,
        user.as_uuid(),
        only.as_deref(),
    )
    .fetch_all(&mut *conn)
    .await?;
    let shortcut = |id: Uuid, short_id, name, logo_updated_at| Shortcut {
        id: OrganizationId::from_uuid(id),
        short_id,
        name,
        logo_updated_at,
    };
    Ok((
        recents
            .into_iter()
            .map(|r| shortcut(r.id, r.short_id, r.name, r.logo_updated_at))
            .collect(),
        favorites
            .into_iter()
            .map(|r| shortcut(r.id, r.short_id, r.name, r.logo_updated_at))
            .collect(),
    ))
}

// Sidebar.

/// The organization's own sidebar layout: `None` if it uses the default.
pub async fn sidebar<'e>(
    ex: impl PgExecutor<'e>,
    id: OrganizationId,
) -> Result<Option<model::SidebarLayout>, Error> {
    let value = sqlx::query_scalar!(
        "select sidebar from organizations where id = $1",
        id.as_uuid()
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    layout(value)
}

/// [`sidebar`], locking the organization's row until the transaction ends.
pub async fn sidebar_for_update<'e>(
    ex: impl PgExecutor<'e>,
    id: OrganizationId,
) -> Result<Option<model::SidebarLayout>, Error> {
    let value = sqlx::query_scalar!(
        "select sidebar from organizations where id = $1 for update",
        id.as_uuid()
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    layout(value)
}

fn layout(value: Option<serde_json::Value>) -> Result<Option<model::SidebarLayout>, Error> {
    value
        .map(|v| serde_json::from_value(v).map_err(|e| Error::Corrupt(e.to_string())))
        .transpose()
}

/// Gives the organization a sidebar layout of its own, or with `None` puts it
/// back on the default.
pub async fn set_sidebar<'e>(
    ex: impl PgExecutor<'e>,
    id: OrganizationId,
    layout: Option<&model::SidebarLayout>,
) -> Result<(), Error> {
    let value = layout
        .map(|l| serde_json::to_value(l).map_err(|e| Error::Corrupt(e.to_string())))
        .transpose()?;
    sqlx::query!(
        "update organizations set sidebar = $2 where id = $1",
        id.as_uuid(),
        value,
    )
    .execute(ex)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::{AddressInput, NewUser, Role};
    use sqlx::PgPool;

    async fn org(conn: &mut PgConnection, name: &str) -> Organization {
        create(conn, &NewOrganization::new(name, None).unwrap())
            .await
            .unwrap()
    }

    async fn user(pool: &PgPool) -> UserId {
        let new = NewUser::new("viewer@example.com", "View", "Er", Role::ReadOnly).unwrap();
        crate::users::create(&mut pool.acquire().await.unwrap(), &new, "x")
            .await
            .unwrap()
            .id
    }

    fn query<'a>(viewer: UserId) -> ListQuery<'a> {
        ListQuery {
            viewer,
            only: None,
            search: "",
            sort: Sort::Name,
            descending: false,
            include_archived: false,
            offset: 0,
            limit: 50,
        }
    }

    fn names(page: &ListPage) -> Vec<&str> {
        page.rows
            .iter()
            .map(|r| r.organization.name.as_str())
            .collect()
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn crud_and_archive(pool: PgPool) {
        let conn = &mut pool.acquire().await.unwrap();
        let org = create(conn, &NewOrganization::new("Acme", Some("AC")).unwrap())
            .await
            .unwrap();
        assert_eq!(get(&pool, org.id).await.unwrap(), org);
        assert!(org.short_id >= 100_000_000);
        assert_eq!(id_for_short_id(&pool, org.short_id).await.unwrap(), org.id);

        let client = types(&pool).await.unwrap()[0].clone();
        let mut next = org.clone();
        next.name = "Acme Ltd".into();
        next.type_id = Some(client.id);
        let updated = update(conn, &next).await.unwrap();
        assert_eq!(updated.name, "Acme Ltd");
        assert_eq!(updated.type_id, Some(client.id));
        assert!(updated.updated_at >= org.updated_at);

        next.status_id = Some(OrganizationStatusId::new());
        assert!(matches!(
            update(conn, &next).await,
            Err(Error::Invalid("unknown status"))
        ));

        let archived = archive(conn, org.id).await.unwrap();
        assert!(archived.is_archived());
        assert!(matches!(
            archive(conn, org.id).await,
            Err(Error::Conflict(_))
        ));
        assert!(matches!(
            get(&pool, OrganizationId::new()).await,
            Err(Error::NotFound)
        ));
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn defaults_and_new_labels(pool: PgPool) {
        let names = |l: Vec<OrganizationType>| l.into_iter().map(|t| t.name).collect::<Vec<_>>();
        assert_eq!(
            names(types(&pool).await.unwrap()),
            ["Client", "Internal", "Partner", "Prospect", "Vendor"]
        );
        let statuses: Vec<_> = statuses(&pool)
            .await
            .unwrap()
            .into_iter()
            .map(|s| s.name)
            .collect();
        assert_eq!(statuses, ["Active", "Inactive"]);
        create_type(&pool, "Reseller").await.unwrap();
        assert!(matches!(
            create_type(&pool, "reseller").await,
            Err(Error::Conflict(_))
        ));
        create_status(&pool, "Onboarding").await.unwrap();
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn labels_rename_archive_and_count(pool: PgPool) {
        let conn = &mut pool.acquire().await.unwrap();
        let reseller = create_label(&pool, LabelKind::Type, "Reseller")
            .await
            .unwrap();
        let mut acme = org(conn, "Acme").await;
        acme.type_id = Some(OrganizationTypeId::from_uuid(reseller.id));
        update(conn, &acme).await.unwrap();
        let gone = org(conn, "Gone").await;
        let mut g = gone.clone();
        g.type_id = acme.type_id;
        update(conn, &g).await.unwrap();
        archive(conn, gone.id).await.unwrap();

        let find = |ls: Vec<Label>, name: &str| ls.into_iter().find(|l| l.name == name);
        let listed = find(labels(&pool, LabelKind::Type).await.unwrap(), "Reseller").unwrap();
        assert_eq!(listed.organization_count, 1);

        assert!(matches!(
            rename_label(conn, LabelKind::Type, reseller.id, "client").await,
            Err(Error::Conflict(_))
        ));
        let old = rename_label(conn, LabelKind::Type, reseller.id, "Distributor")
            .await
            .unwrap();
        assert_eq!(old, "Reseller");

        assert_eq!(
            archive_label(conn, LabelKind::Type, reseller.id)
                .await
                .unwrap(),
            "Distributor"
        );
        assert!(find(labels(&pool, LabelKind::Type).await.unwrap(), "Distributor").is_none());
        assert!(matches!(
            archive_label(conn, LabelKind::Type, reseller.id).await,
            Err(Error::NotFound)
        ));
        assert!(matches!(
            rename_label(conn, LabelKind::Type, reseller.id, "Again").await,
            Err(Error::NotFound)
        ));
        // Organizations keep it; it can no longer be picked; the name is free.
        assert_eq!(get(&pool, acme.id).await.unwrap().type_id, acme.type_id);
        assert!(matches!(
            check_offered(conn, acme.type_id, None).await,
            Err(Error::Invalid(_))
        ));
        create_label(&pool, LabelKind::Type, "Distributor")
            .await
            .unwrap();

        let inactive = find(labels(&pool, LabelKind::Status).await.unwrap(), "Inactive").unwrap();
        archive_label(conn, LabelKind::Status, inactive.id)
            .await
            .unwrap();
        let names: Vec<_> = statuses(&pool)
            .await
            .unwrap()
            .into_iter()
            .map(|s| s.name)
            .collect();
        assert_eq!(names, ["Active"]);
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn list_searches_sorts_and_counts(pool: PgPool) {
        let viewer = user(&pool).await;
        let conn = &mut pool.acquire().await.unwrap();
        let vendor = types(&pool)
            .await
            .unwrap()
            .into_iter()
            .find(|t| t.name == "Vendor")
            .unwrap();
        let globex = org(conn, "Globex").await;
        let acme = org(conn, "acme").await;
        let initech = org(conn, "Initech 100%").await;
        let gone = org(conn, "Umbrella").await;
        archive(conn, gone.id).await.unwrap();
        let mut g = globex.clone();
        g.type_id = Some(vendor.id);
        update(conn, &g).await.unwrap();
        set_favorite(&pool, viewer, initech.id, true).await.unwrap();

        let page = list(conn, &query(viewer)).await.unwrap();
        assert_eq!(names(&page), ["acme", "Globex", "Initech 100%"]);
        assert_eq!((page.matching, page.total), (3, 3));
        assert!(page.rows[2].favorite);
        assert_eq!(page.rows[1].type_name.as_deref(), Some("Vendor"));

        let page = list(
            conn,
            &ListQuery {
                descending: true,
                ..query(viewer)
            },
        )
        .await
        .unwrap();
        assert_eq!(names(&page), ["Initech 100%", "Globex", "acme"]);

        let page = list(
            conn,
            &ListQuery {
                sort: Sort::Type,
                ..query(viewer)
            },
        )
        .await
        .unwrap();
        assert_eq!(names(&page)[0], "Globex");
        let page = list(
            conn,
            &ListQuery {
                sort: Sort::Favorite,
                ..query(viewer)
            },
        )
        .await
        .unwrap();
        assert_eq!(names(&page)[0], "Initech 100%");

        let page = list(
            conn,
            &ListQuery {
                search: "vend",
                ..query(viewer)
            },
        )
        .await
        .unwrap();
        assert_eq!(names(&page), ["Globex"]);
        assert_eq!((page.matching, page.total), (1, 3));
        let page = list(
            conn,
            &ListQuery {
                search: "0%",
                ..query(viewer)
            },
        )
        .await
        .unwrap();
        assert_eq!(names(&page), ["Initech 100%"]);
        let page = list(
            conn,
            &ListQuery {
                search: "a%",
                ..query(viewer)
            },
        )
        .await
        .unwrap();
        assert!(page.rows.is_empty());

        let only = [acme.id];
        let page = list(
            conn,
            &ListQuery {
                only: Some(&only),
                ..query(viewer)
            },
        )
        .await
        .unwrap();
        assert_eq!((names(&page), page.total), (vec!["acme"], 1));

        let page = list(
            conn,
            &ListQuery {
                offset: 1,
                limit: 1,
                ..query(viewer)
            },
        )
        .await
        .unwrap();
        assert_eq!(names(&page), ["Globex"]);
        let page = list(
            conn,
            &ListQuery {
                include_archived: true,
                ..query(viewer)
            },
        )
        .await
        .unwrap();
        assert_eq!(page.total, 4);
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn logos_locations_favorites_and_recents(pool: PgPool) {
        let viewer = user(&pool).await;
        let conn = &mut pool.acquire().await.unwrap();
        let acme = org(conn, "Acme").await;

        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.push(1);
        let at = set_logo(&pool, acme.id, &Avatar::new(png.clone()).unwrap())
            .await
            .unwrap();
        assert_eq!(get(&pool, acme.id).await.unwrap().logo_updated_at, Some(at));
        assert_eq!(logo(&pool, acme.id).await.unwrap().unwrap().data, png);
        assert!(remove_logo(&pool, acme.id).await.unwrap());
        assert!(logo(&pool, acme.id).await.unwrap().is_none());

        assert!(primary_location(&pool, acme.id).await.unwrap().is_none());
        let address = Address::new(AddressInput {
            name: "Head office",
            address_1: "1 Main St",
            ..AddressInput::default()
        })
        .unwrap();
        let first = set_primary_location(conn, acme.id, &address).await.unwrap();
        let moved = Address {
            city: "Springfield".into(),
            ..address
        };
        let second = set_primary_location(conn, acme.id, &moved).await.unwrap();
        assert_eq!(first.id, second.id);
        assert_eq!(
            primary_location(&pool, acme.id)
                .await
                .unwrap()
                .unwrap()
                .address
                .city,
            "Springfield"
        );

        assert!(set_favorite(&pool, viewer, acme.id, true).await.unwrap());
        assert!(!set_favorite(&pool, viewer, acme.id, true).await.unwrap());
        assert!(row(&pool, acme.id, viewer).await.unwrap().favorite);

        let mut orgs = vec![acme.clone()];
        for i in 0..11 {
            orgs.push(org(conn, &format!("Org {i:02}")).await);
        }
        for o in &orgs {
            record_visit(conn, viewer, o.id).await.unwrap();
        }
        let (recents, favorites) = shortcuts(conn, viewer, None).await.unwrap();
        assert_eq!(recents.len(), RECENT_LIMIT as usize);
        assert_eq!(recents[0].name, "Org 10");
        assert!(recents.iter().all(|r| r.id != acme.id));
        assert_eq!(favorites.len(), 1);

        let only = [orgs[11].id];
        let (recents, favorites) = shortcuts(conn, viewer, Some(&only)).await.unwrap();
        assert_eq!(recents.len(), 1);
        assert!(favorites.is_empty());
        assert!(set_favorite(&pool, viewer, acme.id, false).await.unwrap());
    }
}
