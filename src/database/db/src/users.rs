// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! User accounts.

use std::collections::BTreeSet;

use model::{
    Email, GroupId, NewUser, OffsetDateTime, OrganizationId, PersonName, Role, RoleId, User, UserId,
};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::Error;

/// A user with the stored password hash, for login only.
#[derive(Debug, Clone)]
pub struct Credentials {
    pub user: User,
    pub password_hash: String,
    /// The password was set by someone else and must be replaced.
    pub password_change_required: bool,
    /// When a temporary password stops working.
    pub password_expires_at: Option<OffsetDateTime>,
}

impl Credentials {
    /// A temporary password past its time: it signs nobody in.
    pub fn password_expired(&self, now: OffsetDateTime) -> bool {
        self.password_expires_at.is_some_and(|at| at <= now)
    }
}

/// Who chose a password.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordOrigin {
    /// The user, who knows it alone.
    Own,
    /// Someone else: it must be changed at the next sign-in, and works for
    /// [`TEMPORARY_PASSWORD_DAYS`] days.
    Temporary,
}

/// How long a temporary password works.
pub const TEMPORARY_PASSWORD_DAYS: i32 = 7;

/// Sets a user's password hash. `Temporary` requires a change and expires.
pub async fn set_password<'e>(
    ex: impl PgExecutor<'e>,
    id: UserId,
    password_hash: &str,
    origin: PasswordOrigin,
) -> Result<(), Error> {
    let temporary = origin == PasswordOrigin::Temporary;
    let r = sqlx::query!(
        r#"update users set password_hash = $2, password_changed_at = now(),
                  password_change_required = $3,
                  password_expires_at = case when $3 then now() + make_interval(days => $4) end,
                  updated_at = now()
           where id = $1 and archived_at is null"#,
        id.as_uuid(),
        password_hash,
        temporary,
        TEMPORARY_PASSWORD_DAYS,
    )
    .execute(ex)
    .await?;
    if r.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

/// Makes the password a user was created with temporary.
pub async fn require_password_change<'e>(ex: impl PgExecutor<'e>, id: UserId) -> Result<(), Error> {
    sqlx::query!(
        r#"update users set password_change_required = true,
                  password_expires_at = now() + make_interval(days => $2)
           where id = $1"#,
        id.as_uuid(),
        TEMPORARY_PASSWORD_DAYS,
    )
    .execute(ex)
    .await?;
    Ok(())
}

/// The columns of a user row, as the queries here select them.
pub(crate) struct UserRow {
    pub id: Uuid,
    pub short_id: i64,
    pub email: String,
    pub first_name: String,
    pub last_name: String,
    pub role: String,
    pub custom_role_id: Option<Uuid>,
    pub all_organizations: bool,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub archived_at: Option<OffsetDateTime>,
    pub avatar_updated_at: Option<OffsetDateTime>,
    pub last_login_at: Option<OffsetDateTime>,
    pub organization_ids: Vec<Uuid>,
    pub group_ids: Vec<Uuid>,
    pub mfa_enabled: bool,
    pub mfa_required: bool,
}

impl UserRow {
    pub(crate) fn into_user(self) -> Result<User, Error> {
        let corrupt = |e: model::ValidationError| Error::Corrupt(e.to_string());
        Ok(User {
            id: UserId::from_uuid(self.id),
            short_id: self.short_id,
            email: Email::parse(&self.email).map_err(corrupt)?,
            first_name: self.first_name,
            last_name: self.last_name,
            role: Role::from_parts(&self.role, self.custom_role_id.map(RoleId::from_uuid))
                .map_err(corrupt)?,
            created_at: self.created_at,
            updated_at: self.updated_at,
            archived_at: self.archived_at,
            avatar_updated_at: self.avatar_updated_at,
            last_login_at: self.last_login_at,
            all_organizations: self.all_organizations,
            organization_ids: self
                .organization_ids
                .into_iter()
                .map(OrganizationId::from_uuid)
                .collect(),
            group_ids: self.group_ids.into_iter().map(GroupId::from_uuid).collect(),
            mfa_enabled: self.mfa_enabled,
            mfa_required: self.mfa_required,
        })
    }
}

/// Builds a [`User`] from a query record with the columns of [`UserRow`].
macro_rules! user_row {
    ($r:expr) => {
        $crate::users::UserRow {
            id: $r.id,
            short_id: $r.short_id,
            email: $r.email,
            first_name: $r.first_name,
            last_name: $r.last_name,
            role: $r.role,
            custom_role_id: $r.custom_role_id,
            all_organizations: $r.all_organizations,
            created_at: $r.created_at,
            updated_at: $r.updated_at,
            archived_at: $r.archived_at,
            avatar_updated_at: $r.avatar_updated_at,
            last_login_at: $r.last_login_at,
            organization_ids: $r.organization_ids,
            group_ids: $r.group_ids,
            mfa_enabled: $r.mfa_enabled,
            mfa_required: $r.mfa_required,
        }
        .into_user()
    };
}
pub(crate) use user_row;

/// Maps a unique violation on the e-mail address to `Conflict`.
fn email_taken(e: sqlx::Error) -> Error {
    match &e {
        sqlx::Error::Database(d)
            if d.is_unique_violation() && d.constraint() == Some("users_email_key") =>
        {
            Error::Conflict("a user with this e-mail address already exists")
        }
        _ => Error::from(e),
    }
}

/// Maps a foreign key violation to `Invalid(what)`.
pub(crate) fn unknown(what: &'static str) -> impl Fn(sqlx::Error) -> Error {
    move |e| match &e {
        sqlx::Error::Database(d) if d.is_foreign_key_violation() => Error::Invalid(what),
        _ => Error::from(e),
    }
}

/// Unknown custom role is `Invalid`, a taken address `Conflict`.
fn user_write_error(e: sqlx::Error) -> Error {
    match unknown("unknown role")(e) {
        Error::Sqlx(e) => email_taken(e),
        other => other,
    }
}

/// Creates a user with access to all organizations and no groups. Fails with
/// `Conflict` if an active user has the e-mail address, `Invalid` if the
/// custom role does not exist.
pub async fn create(
    conn: &mut PgConnection,
    new: &NewUser,
    password_hash: &str,
) -> Result<User, Error> {
    let id = UserId::new();
    sqlx::query!(
        r#"insert into users (id, email, first_name, last_name, password_hash, role, custom_role_id)
           values ($1, $2, $3, $4, $5, $6, $7)"#,
        id.as_uuid(),
        new.email.as_str(),
        new.name.first,
        new.name.last,
        password_hash,
        new.role.as_str(),
        new.role.custom_id().map(|r| r.as_uuid()),
    )
    .execute(&mut *conn)
    .await
    .map_err(user_write_error)?;
    get(&mut *conn, id).await
}

/// Looks up an active (not archived) user and its password hash by e-mail.
pub async fn find_credentials<'e>(
    ex: impl PgExecutor<'e>,
    email: &Email,
) -> Result<Option<Credentials>, Error> {
    let row = sqlx::query!(
        r#"select u.id, u.short_id, u.email, u.first_name, u.last_name, u.role, u.custom_role_id,
                  u.all_organizations, u.created_at, u.updated_at, u.archived_at,
                  a.updated_at as "avatar_updated_at?", u.last_login_at,
                  array(select uo.organization_id from user_organizations uo
                        where uo.user_id = u.id order by uo.organization_id) as "organization_ids!",
                  array(select gm.group_id from group_members gm
                        where gm.user_id = u.id order by gm.group_id) as "group_ids!",
                  exists(select 1 from user_totp t
                         where t.user_id = u.id and t.confirmed_at is not null) as "mfa_enabled!",
                  u.mfa_required, u.password_hash, u.password_change_required,
                  u.password_expires_at
           from users u left join user_avatars a on a.user_id = u.id
           where u.email = $1 and u.archived_at is null"#,
        email.as_str(),
    )
    .fetch_optional(ex)
    .await?;
    row.map(|r| {
        let password_hash = r.password_hash.clone();
        let (password_change_required, password_expires_at) =
            (r.password_change_required, r.password_expires_at);
        Ok(Credentials {
            user: user_row!(r)?,
            password_hash,
            password_change_required,
            password_expires_at,
        })
    })
    .transpose()
}

/// Fetches a user by id, archived or not.
pub async fn get<'e>(ex: impl PgExecutor<'e>, id: UserId) -> Result<User, Error> {
    let r = sqlx::query!(
        r#"select u.id, u.short_id, u.email, u.first_name, u.last_name, u.role, u.custom_role_id,
                  u.all_organizations, u.created_at, u.updated_at, u.archived_at,
                  a.updated_at as "avatar_updated_at?", u.last_login_at,
                  array(select uo.organization_id from user_organizations uo
                        where uo.user_id = u.id order by uo.organization_id) as "organization_ids!",
                  array(select gm.group_id from group_members gm
                        where gm.user_id = u.id order by gm.group_id) as "group_ids!",
                  exists(select 1 from user_totp t
                         where t.user_id = u.id and t.confirmed_at is not null) as "mfa_enabled!",
                  u.mfa_required
           from users u left join user_avatars a on a.user_id = u.id
           where u.id = $1"#,
        id.as_uuid(),
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    user_row!(r)
}

/// Fetches an active user by id and locks its row until the transaction ends.
/// Archived users are `NotFound`.
pub async fn get_active_for_update<'e>(ex: impl PgExecutor<'e>, id: UserId) -> Result<User, Error> {
    let r = sqlx::query!(
        r#"select u.id, u.short_id, u.email, u.first_name, u.last_name, u.role, u.custom_role_id,
                  u.all_organizations, u.created_at, u.updated_at, u.archived_at,
                  (select a.updated_at from user_avatars a where a.user_id = u.id)
                      as "avatar_updated_at?", u.last_login_at,
                  array(select uo.organization_id from user_organizations uo
                        where uo.user_id = u.id order by uo.organization_id) as "organization_ids!",
                  array(select gm.group_id from group_members gm
                        where gm.user_id = u.id order by gm.group_id) as "group_ids!",
                  exists(select 1 from user_totp t
                         where t.user_id = u.id and t.confirmed_at is not null) as "mfa_enabled!",
                  u.mfa_required
           from users u
           where u.id = $1 and u.archived_at is null
           for update"#,
        id.as_uuid(),
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    user_row!(r)
}

/// All active users, by last name, first name and e-mail address.
pub async fn list_active<'e>(ex: impl PgExecutor<'e>) -> Result<Vec<User>, Error> {
    let rows = sqlx::query!(
        r#"select u.id, u.short_id, u.email, u.first_name, u.last_name, u.role, u.custom_role_id,
                  u.all_organizations, u.created_at, u.updated_at, u.archived_at,
                  a.updated_at as "avatar_updated_at?", u.last_login_at,
                  array(select uo.organization_id from user_organizations uo
                        where uo.user_id = u.id order by uo.organization_id) as "organization_ids!",
                  array(select gm.group_id from group_members gm
                        where gm.user_id = u.id order by gm.group_id) as "group_ids!",
                  exists(select 1 from user_totp t
                         where t.user_id = u.id and t.confirmed_at is not null) as "mfa_enabled!",
                  u.mfa_required
           from users u left join user_avatars a on a.user_id = u.id
           where u.archived_at is null
           order by lower(u.last_name), lower(u.first_name), u.email"#,
    )
    .fetch_all(ex)
    .await?;
    rows.into_iter().map(|r| user_row!(r)).collect()
}

/// Changes an active user's e-mail address, name and role. Fails with
/// `Conflict` if another active user has the address, `Invalid` if the custom
/// role does not exist.
pub async fn update<'e>(
    ex: impl PgExecutor<'e>,
    id: UserId,
    email: &Email,
    name: &PersonName,
    role: Role,
) -> Result<(), Error> {
    let done = sqlx::query!(
        r#"update users set email = $2, first_name = $3, last_name = $4, role = $5,
                  custom_role_id = $6
           where id = $1 and archived_at is null"#,
        id.as_uuid(),
        email.as_str(),
        name.first,
        name.last,
        role.as_str(),
        role.custom_id().map(|r| r.as_uuid()),
    )
    .execute(ex)
    .await
    .map_err(user_write_error)?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

/// Sets which organizations a user works in: all, or those given directly
/// (plus their groups'). `Invalid` if an organization does not exist.
pub async fn set_organizations(
    conn: &mut PgConnection,
    id: UserId,
    all: bool,
    organizations: &BTreeSet<OrganizationId>,
) -> Result<(), Error> {
    sqlx::query!(
        "update users set all_organizations = $2 where id = $1",
        id.as_uuid(),
        all
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "delete from user_organizations where user_id = $1",
        id.as_uuid()
    )
    .execute(&mut *conn)
    .await?;
    let ids: Vec<Uuid> = organizations.iter().map(|o| o.as_uuid()).collect();
    sqlx::query!(
        "insert into user_organizations (user_id, organization_id)
         select $1, unnest($2::uuid[])",
        id.as_uuid(),
        &ids,
    )
    .execute(&mut *conn)
    .await
    .map_err(unknown("unknown organization"))?;
    Ok(())
}

/// Sets the groups a user belongs to. `Invalid` if a group does not exist.
pub async fn set_groups(
    conn: &mut PgConnection,
    id: UserId,
    groups: &BTreeSet<GroupId>,
) -> Result<(), Error> {
    sqlx::query!("delete from group_members where user_id = $1", id.as_uuid())
        .execute(&mut *conn)
        .await?;
    let ids: Vec<Uuid> = groups.iter().map(|g| g.as_uuid()).collect();
    sqlx::query!(
        "insert into group_members (group_id, user_id) select unnest($2::uuid[]), $1",
        id.as_uuid(),
        &ids,
    )
    .execute(&mut *conn)
    .await
    .map_err(unknown("unknown group"))?;
    Ok(())
}

/// Requires (or stops requiring) a second factor of an active user.
pub async fn set_mfa_required<'e>(
    ex: impl PgExecutor<'e>,
    id: UserId,
    required: bool,
) -> Result<(), Error> {
    let done = sqlx::query!(
        "update users set mfa_required = $2 where id = $1 and archived_at is null",
        id.as_uuid(),
        required,
    )
    .execute(ex)
    .await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

/// Archives (deletes) an active user. The row stays for the audit log; the
/// user can no longer sign in and the e-mail address is free again.
pub async fn archive<'e>(ex: impl PgExecutor<'e>, id: UserId) -> Result<(), Error> {
    let done = sqlx::query!(
        "update users set archived_at = now() where id = $1 and archived_at is null",
        id.as_uuid(),
    )
    .execute(ex)
    .await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

/// Notes a successful sign-in and returns its time.
pub async fn record_login<'e>(
    ex: impl PgExecutor<'e>,
    id: UserId,
) -> Result<OffsetDateTime, Error> {
    let r = sqlx::query!(
        "update users set last_login_at = now() where id = $1 returning last_login_at as \"at!\"",
        id.as_uuid()
    )
    .fetch_optional(ex)
    .await?
    .ok_or(Error::NotFound)?;
    Ok(r.at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::PgPool;

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn create_and_find(pool: PgPool) {
        let new = NewUser::new("Admin@Example.com", "Ada", "Lovelace", Role::Admin).unwrap();
        let user = create(&mut pool.acquire().await.unwrap(), &new, "$argon2id$hash")
            .await
            .unwrap();
        assert_eq!(user.email.as_str(), "admin@example.com");
        assert_eq!(user.first_name, "Ada");
        assert_eq!(user.last_name, "Lovelace");

        let creds = find_credentials(&pool, &new.email).await.unwrap().unwrap();
        assert_eq!(creds.user.id, user.id);
        assert_eq!(creds.password_hash, "$argon2id$hash");
        assert_eq!(get(&pool, user.id).await.unwrap(), user);
        assert!((100_000_000..1_000_000_000).contains(&user.short_id));
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn duplicate_email_is_a_conflict(pool: PgPool) {
        let new = NewUser::new("a@example.com", "A", "", Role::ReadOnly).unwrap();
        create(&mut pool.acquire().await.unwrap(), &new, "h")
            .await
            .unwrap();
        assert!(matches!(
            create(&mut pool.acquire().await.unwrap(), &new, "h").await,
            Err(Error::Conflict(_))
        ));
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn list_update_archive_and_reuse_the_address(pool: PgPool) {
        let ada = create(
            &mut pool.acquire().await.unwrap(),
            &NewUser::new("ada@example.com", "Ada", "Lovelace", Role::Admin).unwrap(),
            "h",
        )
        .await
        .unwrap();
        let grace = create(
            &mut pool.acquire().await.unwrap(),
            &NewUser::new("grace@example.com", "Grace", "Hopper", Role::ReadOnly).unwrap(),
            "h",
        )
        .await
        .unwrap();
        assert_ne!(ada.short_id, grace.short_id);
        let names: Vec<_> = list_active(&pool)
            .await
            .unwrap()
            .into_iter()
            .map(|u| u.last_name)
            .collect();
        assert_eq!(names, ["Hopper", "Lovelace"]);

        assert_eq!(grace.last_login_at, None);
        record_login(&pool, grace.id).await.unwrap();
        assert!(get(&pool, grace.id).await.unwrap().last_login_at.is_some());

        update(
            &pool,
            grace.id,
            &Email::parse("g@example.com").unwrap(),
            &PersonName::new("Grace", "Murray Hopper").unwrap(),
            Role::Admin,
        )
        .await
        .unwrap();
        let renamed = get(&pool, grace.id).await.unwrap();
        assert_eq!(
            (renamed.email.as_str(), renamed.role),
            ("g@example.com", Role::Admin)
        );
        assert!(matches!(
            update(
                &pool,
                grace.id,
                &ada.email,
                &PersonName::new("G", "").unwrap(),
                Role::ReadOnly
            )
            .await,
            Err(Error::Conflict(_))
        ));

        archive(&pool, grace.id).await.unwrap();
        assert!(matches!(
            archive(&pool, grace.id).await,
            Err(Error::NotFound)
        ));
        assert!(get(&pool, grace.id).await.unwrap().archived_at.is_some());
        assert_eq!(list_active(&pool).await.unwrap().len(), 1);
        assert!(
            find_credentials(&pool, &renamed.email)
                .await
                .unwrap()
                .is_none()
        );
        assert!(matches!(
            get_active_for_update(&pool, grace.id).await,
            Err(Error::NotFound)
        ));
        // The address of a deleted user can be used again.
        create(
            &mut pool.acquire().await.unwrap(),
            &NewUser::new("g@example.com", "New", "", Role::ReadOnly).unwrap(),
            "h",
        )
        .await
        .unwrap();
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn unknown_user_is_not_found(pool: PgPool) {
        assert!(matches!(
            get(&pool, UserId::new()).await,
            Err(Error::NotFound)
        ));
        let email = Email::parse("nobody@example.com").unwrap();
        assert!(find_credentials(&pool, &email).await.unwrap().is_none());
    }
}
