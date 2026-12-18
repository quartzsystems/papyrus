// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Groups of users and the organizations their members can access.

use model::{Group, GroupId, GroupInput, OrganizationId, UserId};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::{Error, users::unknown};

macro_rules! to_group {
    ($r:expr) => {
        Group {
            id: GroupId::from_uuid($r.id),
            short_id: $r.short_id,
            name: $r.name,
            description: $r.description,
            auto_add_organizations: $r.auto_add_organizations,
            member_ids: $r.member_ids.into_iter().map(UserId::from_uuid).collect(),
            organization_ids: $r
                .organization_ids
                .into_iter()
                .map(OrganizationId::from_uuid)
                .collect(),
            created_at: $r.created_at,
            updated_at: $r.updated_at,
        }
    };
}

/// Maps a unique violation on the name to `Conflict`.
fn name_taken(e: sqlx::Error) -> Error {
    match &e {
        sqlx::Error::Database(d)
            if d.is_unique_violation() && d.constraint() == Some("groups_name_key") =>
        {
            Error::Conflict("a group with this name already exists")
        }
        _ => Error::from(e),
    }
}

/// All groups, by name, with their active members and their organizations.
pub async fn list<'e>(ex: impl PgExecutor<'e>) -> Result<Vec<Group>, Error> {
    let rows = sqlx::query!(
        r#"select g.id, g.short_id, g.name, g.description, g.auto_add_organizations,
                  g.created_at, g.updated_at,
                  array(select gm.user_id from group_members gm join users u on u.id = gm.user_id
                        where gm.group_id = g.id and u.archived_at is null
                        order by gm.user_id) as "member_ids!",
                  array(select go.organization_id from group_organizations go
                        where go.group_id = g.id order by go.organization_id)
                      as "organization_ids!"
           from groups g order by lower(g.name)"#
    )
    .fetch_all(ex)
    .await?;
    Ok(rows.into_iter().map(|r| to_group!(r)).collect())
}

pub async fn get<'e>(ex: impl PgExecutor<'e>, id: GroupId) -> Result<Group, Error> {
    let r = sqlx::query!(
        r#"select g.id, g.short_id, g.name, g.description, g.auto_add_organizations,
                  g.created_at, g.updated_at,
                  array(select gm.user_id from group_members gm join users u on u.id = gm.user_id
                        where gm.group_id = g.id and u.archived_at is null
                        order by gm.user_id) as "member_ids!",
                  array(select go.organization_id from group_organizations go
                        where go.group_id = g.id order by go.organization_id)
                      as "organization_ids!"
           from groups g where g.id = $1"#,
        id.as_uuid()
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    Ok(to_group!(r))
}

/// Locks a group until the transaction ends; `NotFound` if there is none.
pub async fn lock<'e>(ex: impl PgExecutor<'e>, id: GroupId) -> Result<(), Error> {
    sqlx::query_scalar!(
        "select id from groups where id = $1 for update",
        id.as_uuid()
    )
    .fetch_optional(ex)
    .await?
    .map(|_: Uuid| ())
    .ok_or(Error::NotFound)
}

/// Replaces the group's members and organizations with `input`'s.
async fn set_members_and_organizations(
    conn: &mut PgConnection,
    id: GroupId,
    input: &GroupInput,
) -> Result<(), Error> {
    sqlx::query!(
        "delete from group_members where group_id = $1",
        id.as_uuid()
    )
    .execute(&mut *conn)
    .await?;
    let members: Vec<Uuid> = input.member_ids.iter().map(|u| u.as_uuid()).collect();
    sqlx::query!(
        "insert into group_members (group_id, user_id) select $1, unnest($2::uuid[])",
        id.as_uuid(),
        &members,
    )
    .execute(&mut *conn)
    .await
    .map_err(unknown("unknown user"))?;
    sqlx::query!(
        "delete from group_organizations where group_id = $1",
        id.as_uuid()
    )
    .execute(&mut *conn)
    .await?;
    let orgs: Vec<Uuid> = input.organization_ids.iter().map(|o| o.as_uuid()).collect();
    sqlx::query!(
        "insert into group_organizations (group_id, organization_id)
         select $1, unnest($2::uuid[])",
        id.as_uuid(),
        &orgs,
    )
    .execute(&mut *conn)
    .await
    .map_err(unknown("unknown organization"))?;
    Ok(())
}

/// Fails with `Conflict` if another group has the name (ignoring case),
/// `Invalid` if a member or organization does not exist.
pub async fn create(conn: &mut PgConnection, input: &GroupInput) -> Result<Group, Error> {
    let id = GroupId::new();
    sqlx::query!(
        "insert into groups (id, name, description, auto_add_organizations)
         values ($1, $2, $3, $4)",
        id.as_uuid(),
        input.name,
        input.description,
        input.auto_add_organizations,
    )
    .execute(&mut *conn)
    .await
    .map_err(name_taken)?;
    set_members_and_organizations(conn, id, input).await?;
    get(&mut *conn, id).await
}

/// Fails like [`create`], or with `NotFound`.
pub async fn update(
    conn: &mut PgConnection,
    id: GroupId,
    input: &GroupInput,
) -> Result<Group, Error> {
    let done = sqlx::query!(
        "update groups set name = $2, description = $3, auto_add_organizations = $4
         where id = $1",
        id.as_uuid(),
        input.name,
        input.description,
        input.auto_add_organizations,
    )
    .execute(&mut *conn)
    .await
    .map_err(name_taken)?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    set_members_and_organizations(conn, id, input).await?;
    get(&mut *conn, id).await
}

/// Deletes a group; its members lose the organizations it gave them.
pub async fn delete<'e>(ex: impl PgExecutor<'e>, id: GroupId) -> Result<(), Error> {
    let done = sqlx::query!("delete from groups where id = $1", id.as_uuid())
        .execute(ex)
        .await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::{NewOrganization, NewUser, Role};
    use sqlx::PgPool;

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn groups_hold_members_and_organizations(pool: PgPool) {
        let mut conn = pool.acquire().await.unwrap();
        let ada = crate::users::create(
            &mut conn,
            &NewUser::new("ada@example.com", "Ada", "", Role::Editor).unwrap(),
            "h",
        )
        .await
        .unwrap();
        let acme = crate::organizations::create(
            &mut pool.acquire().await.unwrap(),
            &NewOrganization::new("Acme", None).unwrap(),
        )
        .await
        .unwrap();
        let input = GroupInput::new("Tier 1", "Help desk", true, [ada.id], [acme.id]).unwrap();
        let group = create(&mut conn, &input).await.unwrap();
        assert_eq!(group.member_ids, [ada.id]);
        assert_eq!(group.organization_ids, [acme.id]);
        assert_eq!(
            crate::users::get(&pool, ada.id).await.unwrap().group_ids,
            [group.id]
        );

        // Name taken, ignoring case; unknown members are invalid.
        let again = GroupInput::new("TIER 1", "", false, [], []).unwrap();
        assert!(matches!(
            create(&mut conn, &again).await,
            Err(Error::Conflict(_))
        ));
        let ghost = GroupInput::new("Ghosts", "", false, [UserId::new()], []).unwrap();
        let mut tx = pool.begin().await.unwrap();
        assert!(matches!(
            create(&mut tx, &ghost).await,
            Err(Error::Invalid(_))
        ));
        tx.rollback().await.unwrap();

        // New organizations join groups that take them automatically.
        let globex = crate::organizations::create(
            &mut pool.acquire().await.unwrap(),
            &NewOrganization::new("Globex", None).unwrap(),
        )
        .await
        .unwrap();
        crate::organizations::add_to_auto_groups(&pool, globex.id)
            .await
            .unwrap();
        let mut orgs = get(&pool, group.id).await.unwrap().organization_ids;
        orgs.sort();
        let mut expected = vec![acme.id, globex.id];
        expected.sort();
        assert_eq!(orgs, expected);

        let emptied = update(
            &mut conn,
            group.id,
            &GroupInput::new("Tier 1", "", false, [], []).unwrap(),
        )
        .await
        .unwrap();
        assert!(emptied.member_ids.is_empty());
        delete(&pool, group.id).await.unwrap();
        assert!(list(&pool).await.unwrap().is_empty());
        assert!(
            crate::users::get(&pool, ada.id)
                .await
                .unwrap()
                .group_ids
                .is_empty()
        );
    }
}
