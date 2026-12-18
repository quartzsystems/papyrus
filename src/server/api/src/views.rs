// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Wire representations of domain types. Domain types stay free of serde and
//! OpenAPI concerns; these are what the API sends.

use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

/// Instance-wide role.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum RoleView {
    Admin,
    Member,
}

impl From<model::Role> for RoleView {
    fn from(r: model::Role) -> Self {
        match r {
            model::Role::Admin => Self::Admin,
            model::Role::Member => Self::Member,
        }
    }
}

/// A user account.
#[derive(Debug, Serialize, ToSchema)]
pub struct UserView {
    pub id: Uuid,
    pub email: String,
    pub display_name: String,
    pub role: RoleView,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

impl From<&model::User> for UserView {
    fn from(u: &model::User) -> Self {
        Self {
            id: u.id.as_uuid(),
            email: u.email.to_string(),
            display_name: u.display_name.clone(),
            role: u.role.into(),
            created_at: u.created_at,
        }
    }
}
