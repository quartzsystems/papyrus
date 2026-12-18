// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Domain types, identifiers and validation. No I/O.

mod access;
mod avatar;
mod error;
mod id;
mod organization;
mod settings;
mod user;

pub use access::{
    Access, BuiltInRole, CustomRole, Group, GroupInput, MAX_DESCRIPTION_CHARS, MAX_LABEL_CHARS,
    OrganizationAccess, Permission, PermissionSet, Role, RoleInput,
};
pub use avatar::{Avatar, ImageFormat, MAX_AVATAR_BYTES};
pub use error::ValidationError;
pub use id::{
    AuditId, GroupId, LocationId, OrganizationId, OrganizationStatusId, OrganizationTypeId, RoleId,
    SessionId, UserId,
};
pub use organization::{
    Address, AddressInput, Location, MAX_ORGANIZATION_DESCRIPTION_CHARS,
    MAX_ORGANIZATION_LABEL_CHARS, NewOrganization, Organization, OrganizationLabel,
    OrganizationPatch, OrganizationStatus, OrganizationType, organization_label_name,
};
pub use settings::{
    DEFAULT_PASSWORD_LENGTH, MAX_PASSWORD_LENGTH, MIN_PASSWORD_LENGTH, PasswordPolicy,
    SecuritySettings,
};
pub use time::OffsetDateTime;
pub use user::{Email, MAX_NAME_CHARS, NewUser, PersonName, User};
