// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Authorization: the single decision point.
//!
//! Every handler calls [`authorize`] before acting; handlers never inspect roles
//! or permissions themselves. The decision uses the actor's [`Access`]: the
//! permissions of their role and the organizations they can access, directly
//! or through their groups. Administrators may do everything.

use model::{Access, GroupId, OrganizationId, Permission, PermissionSet, Role, RoleId, UserId};

/// Who is acting.
#[derive(Debug, Clone, Copy)]
pub struct Actor<'a> {
    pub user_id: UserId,
    pub role: Role,
    pub access: &'a Access,
}

impl Actor<'_> {
    fn can(&self, p: Permission) -> bool {
        self.access.can(p)
    }

    fn in_organization(&self, org: OrganizationId) -> bool {
        self.access.organizations.allows(org)
    }
}

/// What the actor wants to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Use some part of Admin.
    AdminAccess,
    /// Read one's own session and profile.
    SessionRead,
    /// End one's own session.
    SessionEnd,
    /// List user accounts: to manage users or groups.
    UserList,
    /// Create a user account.
    UserCreate,
    /// Change a user's e-mail address, name, role, organizations or groups.
    UserUpdate,
    /// Delete (archive) a user account.
    UserDelete,
    /// Make someone an administrator, or change or delete an administrator.
    /// Checked in addition to the user action.
    AdministratorManage,
    /// Give a user a role with these permissions, or act on a user who has
    /// them (update, delete, reset their second factor or password): only
    /// with every one of them oneself. Checked in addition to the user action,
    /// against [`Resource::Permissions`].
    RoleAssign,
    /// See a user's profile picture. Everyone signed in sees everyone's.
    UserAvatarRead,
    /// Set or remove a user's profile picture: one's own only.
    UserAvatarUpdate,
    /// List roles: to manage roles or to give users one.
    RoleList,
    RoleCreate,
    RoleUpdate,
    RoleDelete,
    /// List groups: to manage groups or to put users in them.
    GroupList,
    GroupCreate,
    /// Change a group, its members or its organizations.
    GroupUpdate,
    GroupDelete,
    /// Give a user or group access to an organization (on top of the user or
    /// group action): only to one the actor can access.
    OrganizationGrant,
    /// Give a user access to all organizations, or let a group take new ones
    /// automatically: only an actor who has all.
    OrganizationGrantAll,
    /// List the organizations one can access.
    OrganizationList,
    OrganizationCreate,
    OrganizationRead,
    OrganizationUpdate,
    OrganizationArchive,
    /// Add an organization type or status, for everyone to pick from.
    OrganizationLabelCreate,
    /// Rename or archive an organization type or status: an instance setting.
    OrganizationLabelManage,
    /// Add an organization to, or take it from, one's own favorites.
    OrganizationFavorite,
    /// List, add, rename or archive the password categories every
    /// organization is offered: an instance setting.
    PasswordCategoryManage,
    /// See one's own second-factor status.
    MfaRead,
    /// Set up, confirm or turn off one's own second factor, or get new
    /// recovery codes.
    MfaManage,
    /// Turn off someone else's second factor, for a user who lost theirs.
    UserMfaReset,
    /// Change one's own sign-in password.
    PasswordChangeOwn,
    /// Give someone else a temporary sign-in password.
    UserPasswordReset,
    /// Read the activity log: everything everyone did, in the organizations
    /// one may access and outside any.
    ActivityLogRead,
    /// Read the instance settings.
    SettingsRead,
    /// Change the instance settings.
    SettingsUpdate,
    /// Read the password policy, to check a new password before sending it.
    PasswordPolicyRead,
    /// List and read an organization's stored passwords and folders, without
    /// their secret values.
    PasswordRead,
    /// See a stored password's value or its one-time code: audited each time.
    PasswordReveal,
    /// Add a stored password or a folder to an organization.
    PasswordCreate,
    /// Change a stored password, or rename a folder.
    PasswordUpdate,
    /// Archive or restore a stored password.
    PasswordArchive,
    /// List and read an organization's documents and their folders.
    DocumentRead,
    /// Add a document or a folder of documents to an organization.
    DocumentCreate,
    /// Change or move a document, or rename a folder of documents.
    DocumentUpdate,
    /// Archive or restore a document, or delete a folder of documents.
    DocumentArchive,
    /// List, add, rename, recolor or archive the document statuses every
    /// organization's documents can have: an instance setting.
    DocumentStatusManage,
}

/// What the action applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resource {
    /// The instance as a whole: collections and creation.
    Instance,
    /// The session of the given user.
    Session { owner: UserId },
    /// One organization.
    Organization(OrganizationId),
    /// One user account.
    User(UserId),
    /// One custom role.
    Role(RoleId),
    /// One group.
    Group(GroupId),
    /// What a role gives: a built-in role's fixed set, or the custom role's.
    Permissions(PermissionSet),
}

/// The action is not allowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not allowed")]
pub struct Denied;

/// Decides whether `actor` may perform `action` on `resource`.
pub fn authorize(actor: &Actor<'_>, action: Action, resource: Resource) -> Result<(), Denied> {
    use Action::*;
    use Permission as P;
    let allowed = match (action, resource) {
        (AdminAccess, Resource::Instance) => actor
            .access
            .permissions
            .iter()
            .any(Permission::is_administration),
        (SessionRead | SessionEnd, Resource::Session { owner }) => owner == actor.user_id,
        (UserList, Resource::Instance) => actor.can(P::UsersManage) || actor.can(P::GroupsManage),
        (UserCreate, Resource::Instance) => actor.can(P::UsersManage),
        (UserUpdate | UserDelete, Resource::User(_)) => actor.can(P::UsersManage),
        (AdministratorManage, Resource::Instance) => actor.can(P::AdministratorsManage),
        // Nobody gives, or acts on, more than they have themselves.
        (RoleAssign, Resource::Permissions(given)) => {
            actor.role.is_admin() || given.is_subset_of(actor.access.permissions)
        }
        (UserAvatarRead, Resource::User(_)) => true,
        (UserAvatarUpdate, Resource::User(user)) => user == actor.user_id,
        (RoleList, Resource::Instance) => actor.can(P::RolesManage) || actor.can(P::UsersManage),
        (RoleCreate, Resource::Instance) => actor.can(P::RolesManage),
        (RoleUpdate | RoleDelete, Resource::Role(_)) => actor.can(P::RolesManage),
        (GroupList, Resource::Instance) => actor.can(P::GroupsManage) || actor.can(P::UsersManage),
        (GroupCreate, Resource::Instance) => actor.can(P::GroupsManage),
        // Administrators change every group; others only the ones they are in.
        (GroupUpdate | GroupDelete, Resource::Group(group)) => {
            actor.role.is_admin()
                || (actor.can(P::GroupsManage) && actor.access.groups.contains(&group))
        }
        (OrganizationGrant, Resource::Organization(org)) => actor.in_organization(org),
        (OrganizationGrantAll, Resource::Instance) => actor.access.organizations.is_all(),
        (OrganizationList, Resource::Instance) => true,
        // Creating needs access to every organization, the new one included.
        (OrganizationCreate, Resource::Instance) => {
            actor.can(P::OrganizationsCreate) && actor.access.organizations.is_all()
        }
        (OrganizationRead, Resource::Organization(org)) => actor.in_organization(org),
        (OrganizationUpdate, Resource::Organization(org)) => {
            actor.can(P::OrganizationsEdit) && actor.in_organization(org)
        }
        (OrganizationArchive, Resource::Organization(org)) => {
            actor.can(P::OrganizationsArchive) && actor.in_organization(org)
        }
        (OrganizationLabelCreate, Resource::Instance) => actor.can(P::OrganizationsCreate),
        (OrganizationLabelManage, Resource::Instance) => actor.can(P::SettingsManage),
        (OrganizationFavorite, Resource::Organization(org)) => actor.in_organization(org),
        (PasswordCategoryManage | DocumentStatusManage, Resource::Instance) => {
            actor.can(P::SettingsManage)
        }
        (MfaRead | MfaManage, Resource::User(user)) => user == actor.user_id,
        (UserMfaReset, Resource::User(_)) => actor.can(P::UsersManage),
        (PasswordChangeOwn, Resource::User(user)) => user == actor.user_id,
        // The handler refuses one's own (409): that is a change, with the
        // current password.
        (UserPasswordReset, Resource::User(_)) => actor.can(P::UsersManage),
        (ActivityLogRead, Resource::Instance) => actor.can(P::ActivityLogsView),
        (SettingsRead | SettingsUpdate, Resource::Instance) => actor.can(P::SettingsManage),
        (PasswordPolicyRead, Resource::Instance) => true,
        (PasswordRead | PasswordReveal, Resource::Organization(org)) => actor.in_organization(org),
        (PasswordCreate, Resource::Organization(org)) => {
            actor.can(P::DocumentationCreate) && actor.in_organization(org)
        }
        (PasswordUpdate, Resource::Organization(org)) => {
            actor.can(P::DocumentationEdit) && actor.in_organization(org)
        }
        (PasswordArchive, Resource::Organization(org)) => {
            actor.can(P::DocumentationDelete) && actor.in_organization(org)
        }
        (DocumentRead, Resource::Organization(org)) => actor.in_organization(org),
        (DocumentCreate, Resource::Organization(org)) => {
            actor.can(P::DocumentationCreate) && actor.in_organization(org)
        }
        (DocumentUpdate, Resource::Organization(org)) => {
            actor.can(P::DocumentationEdit) && actor.in_organization(org)
        }
        (DocumentArchive, Resource::Organization(org)) => {
            actor.can(P::DocumentationDelete) && actor.in_organization(org)
        }
        // Any other pairing is a programming error; deny it.
        _ => false,
    };
    if allowed { Ok(()) } else { Err(Denied) }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use model::{OrganizationAccess, PermissionSet};

    use super::*;

    fn access(role: Role, organizations: OrganizationAccess) -> Access {
        Access {
            permissions: role.permissions(PermissionSet::EMPTY),
            organizations,
            groups: BTreeSet::new(),
        }
    }

    fn all(role: Role) -> Access {
        access(role, OrganizationAccess::All)
    }

    fn actor(role: Role, access: &Access) -> Actor<'_> {
        Actor {
            user_id: UserId::new(),
            role,
            access,
        }
    }

    fn ok(a: &Actor<'_>, action: Action, resource: Resource) -> bool {
        authorize(a, action, resource).is_ok()
    }

    #[test]
    fn organizations_follow_permissions_and_access() {
        let acme = OrganizationId::new();
        let other = OrganizationId::new();
        let only_acme = OrganizationAccess::Only([acme].into());

        let admin_access = all(Role::Admin);
        let admin = actor(Role::Admin, &admin_access);
        for action in [
            Action::OrganizationRead,
            Action::OrganizationUpdate,
            Action::OrganizationArchive,
        ] {
            assert!(
                ok(&admin, action, Resource::Organization(other)),
                "{action:?}"
            );
        }
        assert!(ok(&admin, Action::OrganizationCreate, Resource::Instance));

        // Editors work in their organizations only, and create none when limited.
        let limited = access(Role::Editor, only_acme.clone());
        let editor = actor(Role::Editor, &limited);
        assert!(ok(
            &editor,
            Action::OrganizationRead,
            Resource::Organization(acme)
        ));
        assert!(ok(
            &editor,
            Action::OrganizationArchive,
            Resource::Organization(acme)
        ));
        assert!(!ok(
            &editor,
            Action::OrganizationRead,
            Resource::Organization(other)
        ));
        assert!(!ok(
            &editor,
            Action::OrganizationUpdate,
            Resource::Organization(other)
        ));
        assert!(!ok(&editor, Action::OrganizationCreate, Resource::Instance));
        let unlimited = all(Role::Editor);
        assert!(ok(
            &actor(Role::Editor, &unlimited),
            Action::OrganizationCreate,
            Resource::Instance
        ));

        // Creators edit but do not archive; read-only users only read.
        let creator_access = access(Role::Creator, only_acme.clone());
        let creator = actor(Role::Creator, &creator_access);
        assert!(ok(
            &creator,
            Action::OrganizationUpdate,
            Resource::Organization(acme)
        ));
        assert!(!ok(
            &creator,
            Action::OrganizationArchive,
            Resource::Organization(acme)
        ));
        let reader_access = access(Role::ReadOnly, only_acme);
        let reader = actor(Role::ReadOnly, &reader_access);
        assert!(ok(
            &reader,
            Action::OrganizationRead,
            Resource::Organization(acme)
        ));
        assert!(!ok(
            &reader,
            Action::OrganizationUpdate,
            Resource::Organization(acme)
        ));
        assert!(ok(&reader, Action::OrganizationList, Resource::Instance));
        assert!(ok(
            &reader,
            Action::OrganizationFavorite,
            Resource::Organization(acme)
        ));
        assert!(!ok(
            &reader,
            Action::OrganizationFavorite,
            Resource::Organization(other)
        ));
        assert!(!ok(
            &reader,
            Action::OrganizationLabelCreate,
            Resource::Instance
        ));
        assert!(ok(
            &admin,
            Action::OrganizationLabelCreate,
            Resource::Instance
        ));
        assert!(ok(
            &admin,
            Action::OrganizationLabelManage,
            Resource::Instance
        ));
        let m = all(Role::Manager);
        let manager = actor(Role::Manager, &m);
        assert!(ok(
            &manager,
            Action::OrganizationLabelCreate,
            Resource::Instance
        ));
        assert!(!ok(
            &manager,
            Action::OrganizationLabelManage,
            Resource::Instance
        ));
        assert!(ok(
            &admin,
            Action::PasswordCategoryManage,
            Resource::Instance
        ));
        assert!(!ok(
            &manager,
            Action::PasswordCategoryManage,
            Resource::Instance
        ));
        assert!(!ok(
            &reader,
            Action::PasswordCategoryManage,
            Resource::Instance
        ));
        assert!(ok(&admin, Action::DocumentStatusManage, Resource::Instance));
        assert!(!ok(
            &manager,
            Action::DocumentStatusManage,
            Resource::Instance
        ));
    }

    #[test]
    fn passwords_follow_documentation_permissions_and_access() {
        let acme = OrganizationId::new();
        let other = OrganizationId::new();
        let only_acme = OrganizationAccess::Only([acme].into());
        let cases = [
            (Role::Admin, true, true, true),
            (Role::Editor, true, true, true),
            (Role::Creator, true, true, false),
            (Role::ReadOnly, false, false, false),
        ];
        for (role, create, update, archive) in cases {
            let a = access(role, only_acme.clone());
            let a = actor(role, &a);
            let here = Resource::Organization(acme);
            assert!(ok(&a, Action::PasswordRead, here), "{role:?}");
            assert!(ok(&a, Action::PasswordReveal, here), "{role:?}");
            assert_eq!(ok(&a, Action::PasswordCreate, here), create, "{role:?}");
            assert_eq!(ok(&a, Action::PasswordUpdate, here), update, "{role:?}");
            assert_eq!(ok(&a, Action::PasswordArchive, here), archive, "{role:?}");
            if role != Role::Admin {
                let there = Resource::Organization(other);
                for action in [
                    Action::PasswordRead,
                    Action::PasswordReveal,
                    Action::PasswordCreate,
                ] {
                    assert!(!ok(&a, action, there), "{role:?} {action:?}");
                }
            }
        }
    }

    #[test]
    fn documents_follow_documentation_permissions() {
        let acme = OrganizationId::new();
        let other = OrganizationId::new();
        let only_acme = OrganizationAccess::Only([acme].into());
        let cases = [
            (Role::Admin, true, true, true),
            (Role::Editor, true, true, true),
            (Role::Creator, true, true, false),
            (Role::ReadOnly, false, false, false),
        ];
        for (role, create, update, archive) in cases {
            let a = access(role, only_acme.clone());
            let a = actor(role, &a);
            let here = Resource::Organization(acme);
            assert!(ok(&a, Action::DocumentRead, here), "{role:?}");
            assert_eq!(ok(&a, Action::DocumentCreate, here), create, "{role:?}");
            assert_eq!(ok(&a, Action::DocumentUpdate, here), update, "{role:?}");
            assert_eq!(ok(&a, Action::DocumentArchive, here), archive, "{role:?}");
            if role != Role::Admin {
                let there = Resource::Organization(other);
                assert!(!ok(&a, Action::DocumentRead, there), "{role:?}");
                assert!(!ok(&a, Action::DocumentCreate, there), "{role:?}");
            }
        }
    }

    #[test]
    fn access_is_granted_only_from_what_one_has() {
        let acme = OrganizationId::new();
        let other = OrganizationId::new();
        let m = access(Role::Manager, OrganizationAccess::Only([acme].into()));
        let manager = actor(Role::Manager, &m);
        assert!(ok(
            &manager,
            Action::OrganizationGrant,
            Resource::Organization(acme)
        ));
        assert!(!ok(
            &manager,
            Action::OrganizationGrant,
            Resource::Organization(other)
        ));
        assert!(!ok(
            &manager,
            Action::OrganizationGrantAll,
            Resource::Instance
        ));
        let a = all(Role::Manager);
        assert!(ok(
            &actor(Role::Manager, &a),
            Action::OrganizationGrantAll,
            Resource::Instance
        ));
    }

    #[test]
    fn administration_by_role() {
        let user = Resource::User(UserId::new());
        let cases = [
            (Role::Admin, true, true, true),
            (Role::Manager, true, true, false),
            (Role::Editor, false, false, false),
            (Role::Creator, false, false, false),
            (Role::ReadOnly, false, false, false),
        ];
        for (role, admin_area, users, roles_and_admins) in cases {
            let a = all(role);
            let a = actor(role, &a);
            assert_eq!(
                ok(&a, Action::AdminAccess, Resource::Instance),
                admin_area,
                "{role:?}"
            );
            assert_eq!(
                ok(&a, Action::UserCreate, Resource::Instance),
                users,
                "{role:?}"
            );
            assert_eq!(ok(&a, Action::UserUpdate, user), users, "{role:?}");
            assert_eq!(ok(&a, Action::UserDelete, user), users, "{role:?}");
            assert_eq!(
                ok(&a, Action::RoleList, Resource::Instance),
                users,
                "{role:?}"
            );
            assert_eq!(
                ok(&a, Action::RoleCreate, Resource::Instance),
                roles_and_admins,
                "{role:?}"
            );
            assert_eq!(
                ok(&a, Action::AdministratorManage, Resource::Instance),
                roles_and_admins,
                "{role:?}"
            );
        }
    }

    #[test]
    fn custom_roles_get_exactly_their_permissions() {
        let role = Role::Custom(RoleId::new());
        let a = Access {
            permissions: PermissionSet::of(&[Permission::ActivityLogsView]),
            organizations: OrganizationAccess::All,
            groups: BTreeSet::new(),
        };
        let a = actor(role, &a);
        assert!(ok(&a, Action::AdminAccess, Resource::Instance));
        assert!(ok(&a, Action::ActivityLogRead, Resource::Instance));
        assert!(!ok(&a, Action::UserList, Resource::Instance));
        assert!(!ok(&a, Action::SettingsRead, Resource::Instance));
        assert!(!ok(&a, Action::OrganizationCreate, Resource::Instance));
    }

    #[test]
    fn managers_change_only_their_own_groups() {
        let mine = GroupId::new();
        let theirs = GroupId::new();
        let mut m = all(Role::Manager);
        m.groups.insert(mine);
        let manager = actor(Role::Manager, &m);
        assert!(ok(&manager, Action::GroupCreate, Resource::Instance));
        assert!(ok(&manager, Action::GroupUpdate, Resource::Group(mine)));
        assert!(!ok(&manager, Action::GroupUpdate, Resource::Group(theirs)));
        assert!(!ok(&manager, Action::GroupDelete, Resource::Group(theirs)));
        let a = all(Role::Admin);
        assert!(ok(
            &actor(Role::Admin, &a),
            Action::GroupDelete,
            Resource::Group(theirs)
        ));
        // A member of the group without the permission cannot change it.
        let mut e = all(Role::Editor);
        e.groups.insert(mine);
        assert!(!ok(
            &actor(Role::Editor, &e),
            Action::GroupUpdate,
            Resource::Group(mine)
        ));
    }

    #[test]
    fn sessions_and_pictures_belong_to_their_owner() {
        let r = all(Role::ReadOnly);
        let m = actor(Role::ReadOnly, &r);
        let a = all(Role::Admin);
        let admin = actor(Role::Admin, &a);
        let own = Resource::Session { owner: m.user_id };
        assert!(ok(&m, Action::SessionRead, own));
        assert!(ok(&m, Action::SessionEnd, own));
        // Not even an admin acts on someone else's session through these actions.
        assert!(!ok(&admin, Action::SessionEnd, own));
        assert!(ok(
            &m,
            Action::UserAvatarRead,
            Resource::User(UserId::new())
        ));
        assert!(ok(&m, Action::UserAvatarUpdate, Resource::User(m.user_id)));
        assert!(!ok(
            &admin,
            Action::UserAvatarUpdate,
            Resource::User(m.user_id)
        ));
    }

    #[test]
    fn second_factor_is_ones_own_and_reset_needs_user_management() {
        let other = Resource::User(UserId::new());
        for role in [
            Role::Admin,
            Role::Manager,
            Role::Editor,
            Role::Creator,
            Role::ReadOnly,
        ] {
            let a = all(role);
            let a = actor(role, &a);
            let own = Resource::User(a.user_id);
            assert!(ok(&a, Action::MfaRead, own), "{role:?}");
            assert!(ok(&a, Action::MfaManage, own), "{role:?}");
            // Nobody, an administrator included, manages someone else's factor.
            assert!(!ok(&a, Action::MfaRead, other), "{role:?}");
            assert!(!ok(&a, Action::MfaManage, other), "{role:?}");
            assert_eq!(
                ok(&a, Action::UserMfaReset, other),
                matches!(role, Role::Admin | Role::Manager),
                "{role:?}"
            );
            assert_eq!(
                ok(&a, Action::SettingsRead, Resource::Instance),
                role == Role::Admin,
                "{role:?}"
            );
            assert_eq!(
                ok(&a, Action::SettingsUpdate, Resource::Instance),
                role == Role::Admin,
                "{role:?}"
            );
            assert!(ok(&a, Action::PasswordPolicyRead, Resource::Instance));
        }
        let custom = Access {
            permissions: PermissionSet::of(&[Permission::UsersManage]),
            organizations: OrganizationAccess::All,
            groups: BTreeSet::new(),
        };
        let c = actor(Role::Custom(RoleId::new()), &custom);
        assert!(ok(&c, Action::UserMfaReset, other));
        assert!(!ok(&c, Action::SettingsRead, Resource::Instance));
        assert!(!ok(&c, Action::MfaRead, Resource::Instance));
        assert!(!ok(&c, Action::SettingsUpdate, other));
    }

    #[test]
    fn passwords_are_changed_by_their_owner_and_reset_by_user_managers() {
        for role in [
            Role::Admin,
            Role::Manager,
            Role::Editor,
            Role::Creator,
            Role::ReadOnly,
        ] {
            let a = all(role);
            let a = actor(role, &a);
            let own = Resource::User(a.user_id);
            let other = Resource::User(UserId::new());
            assert!(ok(&a, Action::PasswordChangeOwn, own), "{role:?}");
            assert!(!ok(&a, Action::PasswordChangeOwn, other), "{role:?}");
            assert_eq!(
                ok(&a, Action::UserPasswordReset, other),
                matches!(role, Role::Admin | Role::Manager),
                "{role:?}"
            );
        }
    }

    #[test]
    fn roles_are_given_only_within_ones_own_permissions() {
        let manager = all(Role::Manager);
        let manager = actor(Role::Manager, &manager);
        let only_users = Access {
            permissions: PermissionSet::of(&[Permission::UsersManage]),
            organizations: OrganizationAccess::All,
            groups: BTreeSet::new(),
        };
        let custom = actor(Role::Custom(RoleId::new()), &only_users);
        let admin = all(Role::Admin);
        let admin = actor(Role::Admin, &admin);
        let of = |role: Role| Resource::Permissions(role.permissions(PermissionSet::EMPTY));
        let own = Resource::Permissions(PermissionSet::of(&[Permission::UsersManage]));
        for role in [Role::Manager, Role::Editor, Role::Creator] {
            assert!(!ok(&custom, Action::RoleAssign, of(role)), "{role:?}");
            assert!(ok(&manager, Action::RoleAssign, of(role)), "{role:?}");
        }
        assert!(ok(&custom, Action::RoleAssign, of(Role::ReadOnly)));
        assert!(ok(&custom, Action::RoleAssign, own));
        assert!(!ok(&manager, Action::RoleAssign, of(Role::Admin)));
        for role in [Role::Admin, Role::Manager, Role::ReadOnly] {
            assert!(ok(&admin, Action::RoleAssign, of(role)), "{role:?}");
        }
        // One more permission than the actor has is too many.
        let more = PermissionSet::of(&[Permission::UsersManage, Permission::GroupsManage]);
        assert!(!ok(
            &custom,
            Action::RoleAssign,
            Resource::Permissions(more)
        ));
    }

    #[test]
    fn mismatched_pairs_are_denied() {
        let a = all(Role::Admin);
        let a = actor(Role::Admin, &a);
        assert!(!ok(
            &a,
            Action::OrganizationCreate,
            Resource::Organization(OrganizationId::new())
        ));
        assert!(!ok(&a, Action::SessionRead, Resource::Instance));
        assert!(!ok(&a, Action::GroupUpdate, Resource::Instance));
    }
}
