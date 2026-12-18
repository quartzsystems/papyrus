// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Authorization: the single decision point.
//!
//! Every handler calls [`authorize`] before acting; handlers never inspect roles
//! themselves. M0 knows two instance-wide roles. Per-organization access groups
//! will be decided here too, by looking at the organization in the
//! [`Resource`], without touching any call site.

use model::{OrganizationId, Role, UserId};

/// Who is acting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Actor {
    pub user_id: UserId,
    pub role: Role,
}

/// What the actor wants to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Use instance administration.
    AdminAccess,
    /// Read one's own session and profile.
    SessionRead,
    /// End one's own session.
    SessionEnd,
    OrganizationList,
    OrganizationCreate,
    OrganizationRead,
    OrganizationUpdate,
    OrganizationArchive,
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
}

/// The action is not allowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not allowed")]
pub struct Denied;

/// Decides whether `actor` may perform `action` on `resource`.
pub fn authorize(actor: &Actor, action: Action, resource: Resource) -> Result<(), Denied> {
    use Action::*;
    let is_admin = actor.role == Role::Admin;
    let allowed = match (action, resource) {
        (AdminAccess, Resource::Instance) => is_admin,
        (SessionRead | SessionEnd, Resource::Session { owner }) => owner == actor.user_id,
        (OrganizationList, Resource::Instance) => true,
        (OrganizationCreate, Resource::Instance) => is_admin,
        (OrganizationRead, Resource::Organization(_)) => true,
        (OrganizationUpdate | OrganizationArchive, Resource::Organization(_)) => is_admin,
        // Any other pairing is a programming error; deny it.
        _ => false,
    };
    if allowed { Ok(()) } else { Err(Denied) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor(role: Role) -> Actor {
        Actor {
            user_id: UserId::new(),
            role,
        }
    }

    #[test]
    fn admins_manage_organizations() {
        let a = actor(Role::Admin);
        let org = Resource::Organization(OrganizationId::new());
        assert!(authorize(&a, Action::OrganizationCreate, Resource::Instance).is_ok());
        assert!(authorize(&a, Action::OrganizationList, Resource::Instance).is_ok());
        for action in [
            Action::OrganizationRead,
            Action::OrganizationUpdate,
            Action::OrganizationArchive,
        ] {
            assert!(authorize(&a, action, org).is_ok(), "{action:?}");
        }
    }

    #[test]
    fn members_read_but_do_not_change_organizations() {
        let m = actor(Role::Member);
        let org = Resource::Organization(OrganizationId::new());
        assert!(authorize(&m, Action::OrganizationList, Resource::Instance).is_ok());
        assert!(authorize(&m, Action::OrganizationRead, org).is_ok());
        assert_eq!(
            authorize(&m, Action::OrganizationCreate, Resource::Instance),
            Err(Denied)
        );
        assert_eq!(authorize(&m, Action::OrganizationUpdate, org), Err(Denied));
        assert_eq!(authorize(&m, Action::OrganizationArchive, org), Err(Denied));
    }

    #[test]
    fn sessions_belong_to_their_owner() {
        let m = actor(Role::Member);
        let admin = actor(Role::Admin);
        let own = Resource::Session { owner: m.user_id };
        assert!(authorize(&m, Action::SessionRead, own).is_ok());
        assert!(authorize(&m, Action::SessionEnd, own).is_ok());
        // Not even an admin acts on someone else's session through these actions.
        assert_eq!(authorize(&admin, Action::SessionEnd, own), Err(Denied));
    }

    #[test]
    fn only_admins_access_administration() {
        assert!(authorize(&actor(Role::Admin), Action::AdminAccess, Resource::Instance).is_ok());
        assert_eq!(
            authorize(
                &actor(Role::Member),
                Action::AdminAccess,
                Resource::Instance
            ),
            Err(Denied)
        );
    }

    #[test]
    fn mismatched_pairs_are_denied() {
        let a = actor(Role::Admin);
        assert_eq!(
            authorize(
                &a,
                Action::OrganizationCreate,
                Resource::Organization(OrganizationId::new())
            ),
            Err(Denied)
        );
        assert_eq!(
            authorize(&a, Action::SessionRead, Resource::Instance),
            Err(Denied)
        );
    }
}
