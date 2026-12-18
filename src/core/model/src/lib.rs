// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Domain types, identifiers and validation. No I/O.

mod avatar;
mod error;
mod id;
mod organization;
mod user;

pub use avatar::{Avatar, ImageFormat, MAX_AVATAR_BYTES};
pub use error::ValidationError;
pub use id::{AuditId, OrganizationId, SessionId, UserId};
pub use organization::{NewOrganization, Organization, OrganizationPatch};
pub use time::OffsetDateTime;
pub use user::{Email, MAX_NAME_CHARS, NewUser, PersonName, Role, User};
