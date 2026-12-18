// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Roles, permissions and organization access.
//!
//! A user has one role: a built-in one, whose permissions are fixed here, or a
//! custom one, whose permissions an administrator picks from [`Permission`]
//! (all but the administrator-only ones). Organization access says which
//! organizations the user works in: all of them, or the ones given to the user
//! and to the user's groups. Administrators always have every permission and
//! every organization.

use std::{collections::BTreeSet, fmt, str::FromStr};

use time::OffsetDateTime;

use crate::{GroupId, OrganizationId, RoleId, User, UserId, ValidationError};

/// One thing a role may allow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Permission {
    /// Create documentation in the organizations the user can access.
    DocumentationCreate,
    /// Edit documentation in the organizations the user can access.
    DocumentationEdit,
    /// Delete documentation in the organizations the user can access.
    DocumentationDelete,
    /// Decide who may see individual items of documentation.
    DocumentationPermissions,
    /// Create organizations; needs access to all organizations.
    OrganizationsCreate,
    /// Rename the organizations the user can access.
    OrganizationsEdit,
    /// Archive the organizations the user can access.
    OrganizationsArchive,
    /// Add, edit and delete users other than administrators.
    UsersManage,
    /// Edit the groups the user belongs to, and create groups.
    GroupsManage,
    /// See the activity logs.
    ActivityLogsView,
    /// Import data; needs access to all organizations.
    DataImport,
    /// Export all data. Administrators only.
    DataExport,
    /// Create, edit and delete custom roles. Administrators only.
    RolesManage,
    /// Change instance settings. Administrators only.
    SettingsManage,
    /// Add, edit and delete administrators. Administrators only.
    AdministratorsManage,
}

impl Permission {
    pub const ALL: [Self; 15] = [
        Self::DocumentationCreate,
        Self::DocumentationEdit,
        Self::DocumentationDelete,
        Self::DocumentationPermissions,
        Self::OrganizationsCreate,
        Self::OrganizationsEdit,
        Self::OrganizationsArchive,
        Self::UsersManage,
        Self::GroupsManage,
        Self::ActivityLogsView,
        Self::DataImport,
        Self::DataExport,
        Self::RolesManage,
        Self::SettingsManage,
        Self::AdministratorsManage,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DocumentationCreate => "documentation.create",
            Self::DocumentationEdit => "documentation.edit",
            Self::DocumentationDelete => "documentation.delete",
            Self::DocumentationPermissions => "documentation.permissions",
            Self::OrganizationsCreate => "organizations.create",
            Self::OrganizationsEdit => "organizations.edit",
            Self::OrganizationsArchive => "organizations.archive",
            Self::UsersManage => "users.manage",
            Self::GroupsManage => "groups.manage",
            Self::ActivityLogsView => "activity_logs.view",
            Self::DataImport => "data.import",
            Self::DataExport => "data.export",
            Self::RolesManage => "roles.manage",
            Self::SettingsManage => "settings.manage",
            Self::AdministratorsManage => "administrators.manage",
        }
    }

    /// Only administrators have it; a custom role cannot.
    pub const fn is_administrator_only(self) -> bool {
        matches!(
            self,
            Self::DataExport
                | Self::RolesManage
                | Self::SettingsManage
                | Self::AdministratorsManage
        )
    }

    /// Opens part of Admin.
    pub const fn is_administration(self) -> bool {
        matches!(
            self,
            Self::UsersManage
                | Self::GroupsManage
                | Self::ActivityLogsView
                | Self::DataImport
                | Self::DataExport
                | Self::RolesManage
                | Self::SettingsManage
                | Self::AdministratorsManage
        )
    }

    const fn bit(self) -> u32 {
        1 << self as u32
    }
}

impl fmt::Display for Permission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Permission {
    type Err = ValidationError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|p| p.as_str() == s)
            .ok_or_else(|| ValidationError::new("permissions", format!("unknown permission '{s}'")))
    }
}

/// A set of permissions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PermissionSet(u32);

impl PermissionSet {
    pub const EMPTY: Self = Self(0);

    pub const fn of(permissions: &[Permission]) -> Self {
        let mut bits = 0;
        let mut i = 0;
        while i < permissions.len() {
            bits |= permissions[i].bit();
            i += 1;
        }
        Self(bits)
    }

    pub fn all() -> Self {
        Self::of(&Permission::ALL)
    }

    pub const fn contains(self, p: Permission) -> bool {
        self.0 & p.bit() != 0
    }

    pub fn insert(&mut self, p: Permission) {
        self.0 |= p.bit();
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Every permission in `self` is in `other`.
    pub const fn is_subset_of(self, other: Self) -> bool {
        self.0 & !other.0 == 0
    }

    pub fn len(self) -> usize {
        self.0.count_ones() as usize
    }

    /// In the order of [`Permission::ALL`].
    pub fn iter(self) -> impl Iterator<Item = Permission> {
        Permission::ALL
            .into_iter()
            .filter(move |p| self.contains(*p))
    }

    /// Parses stored or submitted permission names.
    pub fn parse<S: AsRef<str>>(names: &[S]) -> Result<Self, ValidationError> {
        names
            .iter()
            .map(|n| n.as_ref().parse::<Permission>())
            .collect()
    }

    pub fn names(self) -> Vec<String> {
        self.iter().map(|p| p.as_str().to_owned()).collect()
    }
}

impl FromIterator<Permission> for PermissionSet {
    fn from_iter<I: IntoIterator<Item = Permission>>(iter: I) -> Self {
        let mut set = Self::EMPTY;
        for p in iter {
            set.insert(p);
        }
        set
    }
}

/// The roles every instance has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuiltInRole {
    Admin,
    Manager,
    Editor,
    Creator,
    ReadOnly,
}

impl BuiltInRole {
    pub const ALL: [Self; 5] = [
        Self::Admin,
        Self::Manager,
        Self::Editor,
        Self::Creator,
        Self::ReadOnly,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Manager => "manager",
            Self::Editor => "editor",
            Self::Creator => "creator",
            Self::ReadOnly => "read_only",
        }
    }

    pub fn permissions(self) -> PermissionSet {
        use Permission::*;
        match self {
            Self::Admin => PermissionSet::all(),
            Self::Manager => PermissionSet::of(&[
                DocumentationCreate,
                DocumentationEdit,
                DocumentationDelete,
                DocumentationPermissions,
                OrganizationsCreate,
                OrganizationsEdit,
                OrganizationsArchive,
                UsersManage,
                GroupsManage,
                ActivityLogsView,
                DataImport,
            ]),
            Self::Editor => PermissionSet::of(&[
                DocumentationCreate,
                DocumentationEdit,
                DocumentationDelete,
                DocumentationPermissions,
                OrganizationsCreate,
                OrganizationsEdit,
                OrganizationsArchive,
            ]),
            Self::Creator => PermissionSet::of(&[
                DocumentationCreate,
                DocumentationEdit,
                DocumentationPermissions,
                OrganizationsCreate,
                OrganizationsEdit,
            ]),
            Self::ReadOnly => PermissionSet::EMPTY,
        }
    }
}

impl FromStr for BuiltInRole {
    type Err = ValidationError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|r| r.as_str() == s)
            .ok_or_else(|| ValidationError::new("role", format!("unknown role '{s}'")))
    }
}

/// A user's role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Admin,
    Manager,
    Editor,
    Creator,
    ReadOnly,
    Custom(RoleId),
}

impl Role {
    /// Stored in `users.role`; a custom role also sets `users.custom_role_id`.
    pub const fn as_str(self) -> &'static str {
        match self.built_in() {
            Some(r) => r.as_str(),
            None => "custom",
        }
    }

    pub const fn built_in(self) -> Option<BuiltInRole> {
        match self {
            Self::Admin => Some(BuiltInRole::Admin),
            Self::Manager => Some(BuiltInRole::Manager),
            Self::Editor => Some(BuiltInRole::Editor),
            Self::Creator => Some(BuiltInRole::Creator),
            Self::ReadOnly => Some(BuiltInRole::ReadOnly),
            Self::Custom(_) => None,
        }
    }

    pub const fn custom_id(self) -> Option<RoleId> {
        match self {
            Self::Custom(id) => Some(id),
            _ => None,
        }
    }

    /// The role stored as `role` and `custom_role_id`.
    pub fn from_parts(role: &str, custom: Option<RoleId>) -> Result<Self, ValidationError> {
        match (role, custom) {
            ("custom", Some(id)) => Ok(Self::Custom(id)),
            ("custom", None) => Err(ValidationError::new("role", "custom role without an id")),
            (other, None) => Ok(other.parse::<BuiltInRole>()?.into()),
            (_, Some(_)) => Err(ValidationError::new(
                "role",
                "only a custom role has a custom role id",
            )),
        }
    }

    pub const fn is_admin(self) -> bool {
        matches!(self, Self::Admin)
    }

    /// The role's permissions; `custom` is the custom role's, ignored otherwise.
    pub fn permissions(self, custom: PermissionSet) -> PermissionSet {
        match self.built_in() {
            Some(r) => r.permissions(),
            None => custom,
        }
    }
}

impl From<BuiltInRole> for Role {
    fn from(r: BuiltInRole) -> Self {
        match r {
            BuiltInRole::Admin => Self::Admin,
            BuiltInRole::Manager => Self::Manager,
            BuiltInRole::Editor => Self::Editor,
            BuiltInRole::Creator => Self::Creator,
            BuiltInRole::ReadOnly => Self::ReadOnly,
        }
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Which organizations someone works in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrganizationAccess {
    All,
    Only(BTreeSet<OrganizationId>),
}

impl OrganizationAccess {
    pub fn allows(&self, org: OrganizationId) -> bool {
        match self {
            Self::All => true,
            Self::Only(orgs) => orgs.contains(&org),
        }
    }

    pub const fn is_all(&self) -> bool {
        matches!(self, Self::All)
    }
}

/// What a signed-in user may do: computed from the role, the custom role's
/// permissions and the user's and groups' organizations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Access {
    pub permissions: PermissionSet,
    pub organizations: OrganizationAccess,
    /// The groups the user belongs to.
    pub groups: BTreeSet<GroupId>,
}

impl Access {
    /// `custom` is the custom role's permissions (ignored for built-in
    /// roles); `group_organizations` the organizations of the user's groups.
    pub fn for_user(
        user: &User,
        custom: PermissionSet,
        group_organizations: impl IntoIterator<Item = OrganizationId>,
    ) -> Self {
        let organizations = if user.role.is_admin() || user.all_organizations {
            OrganizationAccess::All
        } else {
            OrganizationAccess::Only(
                user.organization_ids
                    .iter()
                    .copied()
                    .chain(group_organizations)
                    .collect(),
            )
        };
        Self {
            permissions: user.role.permissions(custom),
            organizations,
            groups: user.group_ids.iter().copied().collect(),
        }
    }

    pub fn can(&self, p: Permission) -> bool {
        self.permissions.contains(p)
    }
}

/// Longest role or group name, in characters.
pub const MAX_LABEL_CHARS: usize = 100;
/// Longest role or group description, in characters.
pub const MAX_DESCRIPTION_CHARS: usize = 500;

fn label(field: &'static str, value: &str) -> Result<String, ValidationError> {
    let v = value.trim();
    if v.is_empty() || v.chars().count() > MAX_LABEL_CHARS {
        return Err(ValidationError::new(
            field,
            format!("must be 1 to {MAX_LABEL_CHARS} characters"),
        ));
    }
    Ok(v.to_owned())
}

fn description_text(value: &str) -> Result<String, ValidationError> {
    let v = value.trim();
    if v.chars().count() > MAX_DESCRIPTION_CHARS {
        return Err(ValidationError::new(
            "description",
            format!("must be at most {MAX_DESCRIPTION_CHARS} characters"),
        ));
    }
    Ok(v.to_owned())
}

/// A role an administrator defined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomRole {
    pub id: RoleId,
    pub short_id: i64,
    pub name: String,
    pub description: String,
    pub permissions: PermissionSet,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

/// A custom role's name, description and permissions; validated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleInput {
    pub name: String,
    pub description: String,
    pub permissions: PermissionSet,
}

impl RoleInput {
    pub fn new<S: AsRef<str>>(
        name: &str,
        description: &str,
        permissions: &[S],
    ) -> Result<Self, ValidationError> {
        let permissions = PermissionSet::parse(permissions)?;
        if let Some(p) = permissions.iter().find(|p| p.is_administrator_only()) {
            return Err(ValidationError::new(
                "permissions",
                format!("'{p}' is for administrators only"),
            ));
        }
        Ok(Self {
            name: label("name", name)?,
            description: description_text(description)?,
            permissions,
        })
    }
}

/// A group of users, and the organizations its members can access.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub id: GroupId,
    pub short_id: i64,
    pub name: String,
    pub description: String,
    /// New organizations are added to the group as they are created.
    pub auto_add_organizations: bool,
    /// Active members only.
    pub member_ids: Vec<UserId>,
    pub organization_ids: Vec<OrganizationId>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

/// A group's fields; validated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupInput {
    pub name: String,
    pub description: String,
    pub auto_add_organizations: bool,
    pub member_ids: BTreeSet<UserId>,
    pub organization_ids: BTreeSet<OrganizationId>,
}

impl GroupInput {
    pub fn new(
        name: &str,
        description: &str,
        auto_add_organizations: bool,
        member_ids: impl IntoIterator<Item = UserId>,
        organization_ids: impl IntoIterator<Item = OrganizationId>,
    ) -> Result<Self, ValidationError> {
        Ok(Self {
            name: label("name", name)?,
            description: description_text(description)?,
            auto_add_organizations,
            member_ids: member_ids.into_iter().collect(),
            organization_ids: organization_ids.into_iter().collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subsets() {
        use Permission::*;
        let users = PermissionSet::of(&[UsersManage]);
        let both = PermissionSet::of(&[UsersManage, GroupsManage]);
        assert!(users.is_subset_of(both));
        assert!(!both.is_subset_of(users));
        assert!(PermissionSet::EMPTY.is_subset_of(users));
        assert!(both.is_subset_of(PermissionSet::all()));
    }

    #[test]
    fn permission_names_round_trip() {
        for p in Permission::ALL {
            assert_eq!(p.as_str().parse::<Permission>().unwrap(), p);
        }
        assert!("everything".parse::<Permission>().is_err());
        let set = PermissionSet::parse(&["users.manage", "data.import"]).unwrap();
        assert_eq!(set.names(), ["users.manage", "data.import"]);
    }

    #[test]
    fn built_in_roles_are_nested() {
        let order = [
            BuiltInRole::ReadOnly,
            BuiltInRole::Creator,
            BuiltInRole::Editor,
            BuiltInRole::Manager,
            BuiltInRole::Admin,
        ];
        for pair in order.windows(2) {
            let (lower, higher) = (pair[0].permissions(), pair[1].permissions());
            assert!(lower.iter().all(|p| higher.contains(p)), "{pair:?}");
            assert!(higher.len() > lower.len(), "{pair:?}");
        }
        // Only administrators have the administrator-only permissions.
        for r in BuiltInRole::ALL {
            let has = r
                .permissions()
                .iter()
                .any(Permission::is_administrator_only);
            assert_eq!(has, r == BuiltInRole::Admin, "{r:?}");
        }
    }

    #[test]
    fn roles_are_stored_as_two_parts() {
        let id = RoleId::new();
        assert_eq!(
            Role::from_parts("custom", Some(id)).unwrap(),
            Role::Custom(id)
        );
        assert_eq!(Role::from_parts("read_only", None).unwrap(), Role::ReadOnly);
        assert!(Role::from_parts("custom", None).is_err());
        assert!(Role::from_parts("admin", Some(id)).is_err());
        assert!(Role::from_parts("member", None).is_err());
        assert_eq!(Role::Custom(id).as_str(), "custom");
        let custom = PermissionSet::of(&[Permission::UsersManage]);
        assert_eq!(Role::Custom(id).permissions(custom), custom);
        assert_eq!(Role::ReadOnly.permissions(custom), PermissionSet::EMPTY);
    }

    #[test]
    fn custom_roles_cannot_have_administrator_permissions() {
        assert!(RoleInput::new("Help desk", "", &["users.manage"]).is_ok());
        let err = RoleInput::new("Help desk", "", &["roles.manage"]).unwrap_err();
        assert_eq!(err.field, "permissions");
        assert!(RoleInput::new(" ", "", &[] as &[&str]).is_err());
        assert!(RoleInput::new("x", "", &["nope"]).is_err());
    }

    #[test]
    fn organization_access() {
        let a = OrganizationId::new();
        let b = OrganizationId::new();
        assert!(OrganizationAccess::All.allows(a));
        let only = OrganizationAccess::Only([a].into());
        assert!(only.allows(a));
        assert!(!only.allows(b));
    }
}
