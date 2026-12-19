// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! User accounts: managing them (administrators) and profile pictures.

use axum::{
    body::Body,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use std::collections::BTreeSet;

use model::{
    Avatar, Email, GroupId, MAX_AVATAR_BYTES, NewUser, OrganizationId, PermissionSet, PersonName,
    Role, UserId, ValidationError,
};
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

use authz::{Action, Resource};

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::{Json, Path},
    hashing, routes,
    session::{ClientIp, CurrentSession},
    views::{RoleView, UserView},
};

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateUser {
    pub email: String,
    /// Not empty.
    pub first_name: String,
    /// May be empty.
    #[serde(default)]
    pub last_name: String,
    /// Only administrators can make administrators.
    pub role: RoleView,
    /// Required when `role` is `custom`, absent otherwise.
    #[serde(default)]
    pub custom_role_id: Option<Uuid>,
    /// Work in every organization (default true). Only someone who does can
    /// give it.
    #[serde(default = "yes")]
    pub all_organizations: bool,
    /// Organizations given directly; only ones you can access yourself.
    #[serde(default)]
    pub organization_ids: Vec<Uuid>,
    /// Groups to put the user in; only ones you may change.
    #[serde(default)]
    pub group_ids: Vec<Uuid>,
    /// Require a second factor of this user (default false): they set one up
    /// at their first sign-in.
    #[serde(default)]
    pub mfa_required: bool,
    /// The first password, as the password policy (`GET /password-policy`)
    /// requires. It is temporary: the user must choose their own when they
    /// first sign in, and it stops working after seven days.
    pub password: String,
}

/// Your new sign-in password.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangePassword {
    pub current_password: String,
    /// As the password policy (`GET /password-policy`) requires, and not the
    /// current one.
    pub new_password: String,
    /// A code from the authenticator app, or a recovery code: required when
    /// you use two-factor authentication.
    #[serde(default)]
    pub code: Option<String>,
}

impl std::fmt::Debug for ChangePassword {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChangePassword").finish_non_exhaustive()
    }
}

/// A temporary password for someone else.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ResetPassword {
    /// As the password policy requires. The user must replace it when they
    /// sign in with it, and it stops working after seven days.
    pub password: String,
}

impl std::fmt::Debug for ResetPassword {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResetPassword").finish_non_exhaustive()
    }
}

/// Checks a new password against the absolute bounds and the instance's
/// policy, naming `field` in the problem.
pub(crate) async fn check_new_password(
    state: &AppState,
    field: &'static str,
    password: &str,
) -> ApiResult<()> {
    authn::check_password_policy(password)
        .map_err(|e| ValidationError::new(field, e.to_string()))?;
    db::settings::security(&state.pool)
        .await?
        .password_policy
        .check(password)
        .map_err(|e| ValidationError::new(field, e.message))?;
    Ok(())
}

impl std::fmt::Debug for CreateUser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreateUser")
            .field("email", &self.email)
            .finish_non_exhaustive()
    }
}

fn yes() -> bool {
    true
}

/// Partial update: omitted fields are unchanged.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateUser {
    pub email: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    /// You cannot change your own role; only administrators can give or take
    /// away the administrator role.
    pub role: Option<RoleView>,
    /// With `role`: required when it is `custom`, absent otherwise.
    pub custom_role_id: Option<Uuid>,
    pub all_organizations: Option<bool>,
    /// Replaces the organizations given directly.
    pub organization_ids: Option<Vec<Uuid>>,
    /// Replaces the user's groups.
    pub group_ids: Option<Vec<Uuid>>,
    /// Require a second factor of this user, whatever the instance setting.
    pub mfa_required: Option<bool>,
}

fn audit<'a>(
    current: &CurrentSession,
    ip: Option<std::net::IpAddr>,
    action: &'a str,
    user: UserId,
    detail: serde_json::Value,
) -> db::audit::Entry<'a> {
    db::audit::Entry {
        actor_id: Some(current.user().id),
        organization_id: None,
        action,
        resource_type: "user",
        resource_id: Some(user.as_uuid()),
        ip,
        detail,
    }
}

/// A role as the audit log names it.
fn role_detail(role: Role) -> serde_json::Value {
    match role.custom_id() {
        Some(id) => serde_json::json!({ "role": "custom", "custom_role_id": id }),
        None => serde_json::json!({ "role": role.as_str() }),
    }
}

/// Checks that the actor may give the organizations `after` adds to `before`,
/// and all organizations if `all_after` newly gives them.
pub(crate) fn authorize_grants(
    current: &CurrentSession,
    all_before: bool,
    all_after: bool,
    before: &[OrganizationId],
    after: &BTreeSet<OrganizationId>,
) -> Result<(), ApiError> {
    if all_after && !all_before {
        current.authorize(Action::OrganizationGrantAll, Resource::Instance)?;
    }
    for org in after.iter().filter(|o| !before.contains(o)) {
        current.authorize(Action::OrganizationGrant, Resource::Organization(*org))?;
    }
    Ok(())
}

/// Changing someone's groups changes those groups.
/// Checks that the actor has every permission `role` gives: to give it to
/// someone, or to act on someone who has it. A custom role's are loaded; an
/// unknown one is invalid input, as when it is stored.
pub(crate) async fn authorize_role<'e>(
    current: &CurrentSession,
    ex: impl db::PgExecutor<'e>,
    role: Role,
) -> ApiResult<()> {
    let permissions = match role.custom_id() {
        None => role.permissions(PermissionSet::EMPTY),
        Some(id) => match db::roles::get(ex, id).await {
            Ok(r) => r.permissions,
            Err(db::Error::NotFound) => return Err(db::Error::Invalid("unknown role").into()),
            Err(e) => return Err(e.into()),
        },
    };
    current.authorize(Action::RoleAssign, Resource::Permissions(permissions))?;
    Ok(())
}

fn authorize_group_changes(
    current: &CurrentSession,
    before: &[GroupId],
    after: &BTreeSet<GroupId>,
) -> Result<(), ApiError> {
    let added = after.iter().filter(|g| !before.contains(g));
    let removed = before.iter().filter(|g| !after.contains(g));
    for group in added.chain(removed) {
        current.authorize(Action::GroupUpdate, Resource::Group(*group))?;
    }
    Ok(())
}

/// The organizations an actor limited to some cannot see, out of `ids`.
pub(crate) fn hidden_organizations(
    current: &CurrentSession,
    ids: &[OrganizationId],
) -> BTreeSet<OrganizationId> {
    ids.iter()
        .copied()
        .filter(|o| !current.access().organizations.allows(*o))
        .collect()
}

/// Leaves out of `ids` the organizations the actor cannot access, so their
/// ids do not reach someone who may not know of them.
pub(crate) fn visible_organization_ids(current: &CurrentSession, ids: &mut Vec<Uuid>) {
    ids.retain(|o| {
        current
            .access()
            .organizations
            .allows(OrganizationId::from_uuid(*o))
    });
}

/// A user as the actor may see them.
fn user_view(current: &CurrentSession, user: &model::User) -> UserView {
    let mut view = UserView::from(user);
    visible_organization_ids(current, &mut view.organization_ids);
    view
}

/// Ids as a set of typed ids.
pub(crate) fn id_set<T: Ord>(ids: &[Uuid], f: fn(Uuid) -> T) -> BTreeSet<T> {
    ids.iter().copied().map(f).collect()
}

/// All active users, by last name.
#[utoipa::path(
    get,
    path = "/users",
    tag = "users",
    operation_id = "listUsers",
    security(("session" = [])),
    responses(
        (status = OK, description = "The users", body = [UserView]),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Cannot manage users or groups",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    current: CurrentSession,
) -> ApiResult<axum::Json<Vec<UserView>>> {
    current.authorize(Action::UserList, Resource::Instance)?;
    let users = db::users::list_active(&state.pool).await?;
    Ok(axum::Json(
        users.iter().map(|u| user_view(&current, u)).collect(),
    ))
}

/// Create a user who can sign in with the given password.
#[utoipa::path(
    post,
    path = "/users",
    tag = "users",
    operation_id = "createUser",
    request_body = CreateUser,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = CREATED, description = "Created", body = UserView,
            headers(("location" = String, description = "URL of the new user"))),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The e-mail address is taken",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid input",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Json(body): Json<CreateUser>,
) -> ApiResult<impl IntoResponse> {
    current.authorize(Action::UserCreate, Resource::Instance)?;
    let role = body.role.with_custom(body.custom_role_id)?;
    if role.is_admin() {
        current.authorize(Action::AdministratorManage, Resource::Instance)?;
    }
    let organizations = id_set(&body.organization_ids, OrganizationId::from_uuid);
    let groups = id_set(&body.group_ids, GroupId::from_uuid);
    authorize_grants(&current, false, body.all_organizations, &[], &organizations)?;
    authorize_group_changes(&current, &[], &groups)?;
    authorize_role(&current, &state.pool, role).await?;
    let new = NewUser::new(&body.email, &body.first_name, &body.last_name, role)?;
    check_new_password(&state, "password", &body.password).await?;
    let hash = hashing::hash(&state, body.password).await?;

    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let created = db::users::create(&mut tx, &new, &hash)
        .await
        .map_err(email_conflict)?;
    db::users::set_organizations(&mut tx, created.id, body.all_organizations, &organizations)
        .await?;
    db::users::set_groups(&mut tx, created.id, &groups).await?;
    if body.mfa_required {
        db::users::set_mfa_required(&mut *tx, created.id, true).await?;
    }
    // The creator knows it: the user replaces it at their first sign-in.
    db::users::require_password_change(&mut *tx, created.id).await?;
    let user = db::users::get(&mut *tx, created.id).await?;
    let mut detail = role_detail(user.role);
    detail["email"] = user.email.as_str().into();
    detail["all_organizations"] = user.all_organizations.into();
    detail["organization_ids"] = serde_json::json!(user.organization_ids);
    detail["group_ids"] = serde_json::json!(user.group_ids);
    detail["mfa_required"] = user.mfa_required.into();
    db::audit::record(
        &mut *tx,
        &audit(&current, ip, "user.create", user.id, detail),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, format!("/api/v1/users/{}", user.id))],
        axum::Json(user_view(&current, &user)),
    ))
}

/// Change a user's e-mail address, name, role, organizations, groups, or
/// whether they must use a second factor.
#[utoipa::path(
    patch,
    path = "/users/{id}",
    tag = "users",
    operation_id = "updateUser",
    params(("id" = Uuid, Path, description = "User id")),
    request_body = UpdateUser,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Updated", body = UserView),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such user",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The e-mail address is taken, or you tried to change your own role or whether you must use a second factor",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid input",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateUser>,
) -> ApiResult<axum::Json<UserView>> {
    let id = UserId::from_uuid(id);
    current.authorize(Action::UserUpdate, Resource::User(id))?;

    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let before = db::users::get_active_for_update(&mut *tx, id).await?;
    let email = match &body.email {
        Some(e) => Email::parse(e)?,
        None => before.email.clone(),
    };
    let name = PersonName::new(
        body.first_name.as_deref().unwrap_or(&before.first_name),
        body.last_name.as_deref().unwrap_or(&before.last_name),
    )?;
    let role = match body.role {
        Some(r) => r.with_custom(body.custom_role_id)?,
        None => before.role,
    };
    // So there is always an administrator: nobody can demote themselves.
    if id == current.user().id && role != before.role {
        return Err(ApiError::conflict(
            "own_role",
            "You cannot change your own role.",
        ));
    }
    if before.role.is_admin() || role.is_admin() {
        current.authorize(Action::AdministratorManage, Resource::Instance)?;
    }
    authorize_role(&current, &mut *tx, before.role).await?;
    if role != before.role {
        authorize_role(&current, &mut *tx, role).await?;
    }
    let all = body.all_organizations.unwrap_or(before.all_organizations);
    // The ones the actor cannot see were left out of what they were shown,
    // so a list sent back keeps them.
    let organizations = match &body.organization_ids {
        Some(ids) => {
            let mut set = id_set(ids, OrganizationId::from_uuid);
            set.extend(hidden_organizations(&current, &before.organization_ids));
            set
        }
        None => before.organization_ids.iter().copied().collect(),
    };
    let groups = match &body.group_ids {
        Some(ids) => id_set(ids, GroupId::from_uuid),
        None => before.group_ids.iter().copied().collect(),
    };
    authorize_grants(
        &current,
        before.all_organizations,
        all,
        &before.organization_ids,
        &organizations,
    )?;
    authorize_group_changes(&current, &before.group_ids, &groups)?;

    let mut changes = serde_json::Map::new();
    if email != before.email {
        changes.insert(
            "email".into(),
            serde_json::json!({ "from": before.email.as_str(), "to": email.as_str() }),
        );
    }
    if name.first != before.first_name || name.last != before.last_name {
        changes.insert(
            "name".into(),
            serde_json::json!({
                "from": [before.first_name, before.last_name],
                "to": [name.first, name.last],
            }),
        );
    }
    if role != before.role {
        changes.insert(
            "role".into(),
            serde_json::json!({ "from": role_detail(before.role), "to": role_detail(role) }),
        );
    }
    if all != before.all_organizations {
        changes.insert(
            "all_organizations".into(),
            serde_json::json!({ "from": before.all_organizations, "to": all }),
        );
    }
    let old_orgs: BTreeSet<_> = before.organization_ids.iter().copied().collect();
    if organizations != old_orgs {
        changes.insert(
            "organization_ids".into(),
            serde_json::json!({ "from": old_orgs, "to": organizations }),
        );
    }
    let old_groups: BTreeSet<_> = before.group_ids.iter().copied().collect();
    if groups != old_groups {
        changes.insert(
            "group_ids".into(),
            serde_json::json!({ "from": old_groups, "to": groups }),
        );
    }
    let mfa_required = body.mfa_required.unwrap_or(before.mfa_required);
    // Your own second factor you turn on yourself, at /me/mfa.
    if id == current.user().id && mfa_required != before.mfa_required {
        return Err(ApiError::conflict(
            "own_mfa_required",
            "You cannot require two-factor authentication of yourself here.",
        ));
    }
    if mfa_required != before.mfa_required {
        changes.insert(
            "mfa_required".into(),
            serde_json::json!({ "from": before.mfa_required, "to": mfa_required }),
        );
    }
    if changes.is_empty() {
        return Ok(axum::Json(user_view(&current, &before)));
    }
    db::users::update(&mut *tx, id, &email, &name, role)
        .await
        .map_err(email_conflict)?;
    db::users::set_organizations(&mut tx, id, all, &organizations).await?;
    db::users::set_groups(&mut tx, id, &groups).await?;
    db::users::set_mfa_required(&mut *tx, id, mfa_required).await?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "user.update",
            id,
            serde_json::Value::Object(changes),
        ),
    )
    .await?;
    let after = db::users::get(&mut *tx, id).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(user_view(&current, &after)))
}

/// Delete a user: they can no longer sign in and are signed out everywhere.
/// The account is archived, not erased, so the audit log keeps its name; the
/// e-mail address can be used for a new user.
#[utoipa::path(
    delete,
    path = "/users/{id}",
    tag = "users",
    operation_id = "deleteUser",
    params(("id" = Uuid, Path, description = "User id")),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "Deleted"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such user",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "You tried to delete your own account",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn delete(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let id = UserId::from_uuid(id);
    current.authorize(Action::UserDelete, Resource::User(id))?;
    if id == current.user().id {
        return Err(ApiError::conflict(
            "own_account",
            "You cannot delete your own account.",
        ));
    }

    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let user = db::users::get_active_for_update(&mut *tx, id).await?;
    if user.role.is_admin() {
        current.authorize(Action::AdministratorManage, Resource::Instance)?;
    }
    authorize_role(&current, &mut *tx, user.role).await?;
    db::users::archive(&mut *tx, id).await?;
    let sessions = db::sessions::delete_for_user(&mut *tx, id).await?;
    db::mfa::remove_all(&mut tx, id).await?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "user.delete",
            id,
            serde_json::json!({ "email": user.email.as_str(), "sessions_ended": sessions }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Change your sign-in password. Needs the current one, and a code from the
/// authenticator app or a recovery code if you use two-factor
/// authentication. Your other sessions end; this one stays.
#[utoipa::path(
    post,
    path = "/me/password",
    tag = "users",
    operation_id = "changeMyPassword",
    request_body = ChangePassword,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "Changed; your other sessions are signed out"),
        (status = UNAUTHORIZED, description = "The current password is wrong (invalid_credentials), or no valid session",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "The new password breaks the policy or is the current one (validation_failed), the code is missing (mfa_code_required) or wrong (mfa_invalid_code)",
            body = Problem, content_type = "application/problem+json"),
        (status = TOO_MANY_REQUESTS, description = "Too many wrong passwords or codes",
            body = Problem, content_type = "application/problem+json"),
        (status = SERVICE_UNAVAILABLE, description = "Too many password checks at once (busy)",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn change_my_password(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Json(body): Json<ChangePassword>,
) -> ApiResult<StatusCode> {
    let user = current.user().clone();
    current.authorize(Action::PasswordChangeOwn, Resource::User(user.id))?;
    check_new_password(&state, "new_password", &body.new_password).await?;
    if body.new_password == body.current_password {
        return Err(ValidationError::new(
            "new_password",
            "must be different from the current password",
        )
        .into());
    }
    let totp = db::mfa::totp(&state.pool, user.id)
        .await?
        .filter(db::mfa::Totp::is_confirmed);
    let code = match (&totp, body.code.as_deref().map(str::trim)) {
        (Some(_), None | Some("")) => {
            return Err(ApiError::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "mfa_code_required",
                "Enter a code from your authenticator app or a recovery code.",
            ));
        }
        (_, code) => code,
    };
    routes::mfa::check_password(&state, ip, &user, body.current_password).await?;
    let hash = hashing::hash(&state, body.new_password).await?;

    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let mut detail = serde_json::json!({});
    if let (Some(row), Some(code)) = (&totp, code) {
        let factor = routes::mfa::reauthenticate(&state, &mut tx, user.id, row, code).await?;
        detail["with"] = factor.method().into();
    }
    db::users::set_password(&mut *tx, user.id, &hash, db::users::PasswordOrigin::Own).await?;
    // Links e-mailed earlier would undo it.
    db::password_resets::delete_for_user(&mut *tx, user.id).await?;
    let sessions = db::sessions::delete_others(&mut *tx, user.id, current.0.id).await?;
    let challenges = db::mfa::delete_challenges_for_user(&mut *tx, user.id).await?;
    detail["other_sessions_ended"] = sessions.into();
    detail["challenges_ended"] = challenges.into();
    detail["was_temporary"] = current.0.password_change_required.into();
    db::audit::record(
        &mut *tx,
        &audit(&current, ip, "user.password_changed", user.id, detail),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Give a user a temporary password, for someone who forgot theirs. They must
/// replace it when they sign in with it, it stops working after seven days,
/// and they are signed out everywhere now. Not for your own: use
/// `POST /me/password`.
#[utoipa::path(
    post,
    path = "/users/{id}/password",
    tag = "users",
    operation_id = "resetUserPassword",
    params(("id" = Uuid, Path, description = "User id")),
    request_body = ResetPassword,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "Set; the user is signed out everywhere"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such user",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "It is your own account (own_account)",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "The password breaks the policy",
            body = Problem, content_type = "application/problem+json"),
        (status = SERVICE_UNAVAILABLE, description = "Too many password checks at once (busy)",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn reset_password(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
    Json(body): Json<ResetPassword>,
) -> ApiResult<StatusCode> {
    let id = UserId::from_uuid(id);
    current.authorize(Action::UserPasswordReset, Resource::User(id))?;
    if id == current.user().id {
        return Err(ApiError::conflict(
            "own_account",
            "To change your own password, use your account menu.",
        ));
    }
    // Before the hashing; checked again under the row lock below.
    let target = db::users::get(&state.pool, id).await?;
    if !target.is_active() {
        return Err(ApiError::not_found("The resource does not exist."));
    }
    if target.role.is_admin() {
        current.authorize(Action::AdministratorManage, Resource::Instance)?;
    }
    authorize_role(&current, &state.pool, target.role).await?;
    check_new_password(&state, "password", &body.password).await?;
    let hash = hashing::hash(&state, body.password).await?;

    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let user = db::users::get_active_for_update(&mut *tx, id).await?;
    if user.role.is_admin() {
        current.authorize(Action::AdministratorManage, Resource::Instance)?;
    }
    authorize_role(&current, &mut *tx, user.role).await?;
    db::users::set_password(&mut *tx, id, &hash, db::users::PasswordOrigin::Temporary).await?;
    db::password_resets::delete_for_user(&mut *tx, id).await?;
    let sessions = db::sessions::delete_for_user(&mut *tx, id).await?;
    let challenges = db::mfa::delete_challenges_for_user(&mut *tx, id).await?;
    db::audit::record(
        &mut *tx,
        &audit(
            &current,
            ip,
            "user.password_reset",
            id,
            serde_json::json!({
                "email": user.email.as_str(),
                "sessions_ended": sessions,
                "challenges_ended": challenges,
            }),
        ),
    )
    .await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}

/// A taken e-mail address, as a conflict the UI can show at the field.
fn email_conflict(e: db::Error) -> ApiError {
    match e {
        db::Error::Conflict(_) => ApiError::conflict(
            "email_taken",
            "Another user already has this e-mail address.",
        ),
        other => other.into(),
    }
}

/// A user's profile picture. The URL comes from `avatar_url` and changes with
/// the picture, so the response may be cached for good.
#[utoipa::path(
    get,
    path = "/users/{id}/avatar",
    tag = "users",
    operation_id = "getUserAvatar",
    params(("id" = Uuid, Path, description = "User id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The picture",
            content(
                (Vec<u8> = "image/png"),
                (Vec<u8> = "image/jpeg"),
                (Vec<u8> = "image/webp"),
            )),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such user, or the user has the default picture",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn avatar(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<Uuid>,
) -> ApiResult<Response> {
    let id = UserId::from_uuid(id);
    current.authorize(Action::UserAvatarRead, Resource::User(id))?;
    let stored = db::avatars::get(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::not_found("This user has no profile picture."))?;
    Ok((
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static(stored.format.content_type()),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, max-age=31536000, immutable"),
            ),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
            // Opened on its own, the image may do nothing but show.
            (
                header::CONTENT_SECURITY_POLICY,
                HeaderValue::from_static("default-src 'none'; sandbox"),
            ),
        ],
        stored.data,
    )
        .into_response())
}

/// Set or replace your profile picture. The body is the image itself: PNG,
/// JPEG or WebP, at most 512 KiB. The format is read from the file, whatever
/// the Content-Type says.
#[utoipa::path(
    put,
    path = "/me/avatar",
    tag = "users",
    operation_id = "setMyAvatar",
    request_body(
        description = "The image file",
        content(
            (Vec<u8> = "image/png"),
            (Vec<u8> = "image/jpeg"),
            (Vec<u8> = "image/webp"),
        )
    ),
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "The user, with the new avatar_url", body = UserView),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
        (status = PAYLOAD_TOO_LARGE, description = "The image is larger than 512 KiB",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "The file is not a PNG, JPEG or WebP image",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn set_my_avatar(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    body: Body,
) -> ApiResult<axum::Json<UserView>> {
    let id = current.user().id;
    current.authorize(Action::UserAvatarUpdate, Resource::User(id))?;
    let data = axum::body::to_bytes(body, MAX_AVATAR_BYTES)
        .await
        .map_err(|_| {
            ApiError::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "too_large",
                format!("The image is larger than {} KiB.", MAX_AVATAR_BYTES / 1024),
            )
        })?;
    let avatar = Avatar::new(data.to_vec())?;

    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    db::avatars::set(&mut *tx, id, &avatar).await?;
    db::audit::record(
        &mut *tx,
        &db::audit::Entry {
            actor_id: Some(id),
            organization_id: None,
            action: "user.avatar_set",
            resource_type: "user",
            resource_id: Some(id.as_uuid()),
            ip,
            detail: serde_json::json!({
                "content_type": avatar.format().content_type(),
                "bytes": avatar.data().len(),
            }),
        },
    )
    .await?;
    let user = db::users::get(&mut *tx, id).await?;
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(axum::Json(UserView::from(&user)))
}

/// Remove your profile picture, going back to the default one. Succeeds
/// whether or not you had one.
#[utoipa::path(
    delete,
    path = "/me/avatar",
    tag = "users",
    operation_id = "removeMyAvatar",
    security(("session" = [], "csrf" = [])),
    responses(
        (status = NO_CONTENT, description = "The default picture is in use"),
        (status = UNAUTHORIZED, description = "No valid session",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn remove_my_avatar(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
) -> ApiResult<StatusCode> {
    let id = current.user().id;
    current.authorize(Action::UserAvatarUpdate, Resource::User(id))?;
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    if db::avatars::remove(&mut *tx, id).await? {
        db::audit::record(
            &mut *tx,
            &db::audit::Entry {
                actor_id: Some(id),
                organization_id: None,
                action: "user.avatar_remove",
                resource_type: "user",
                resource_id: Some(id.as_uuid()),
                ip,
                detail: serde_json::json!({}),
            },
        )
        .await?;
    }
    tx.commit().await.map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}
