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

/// A user account. The full name is `first_name` and `last_name` joined by a
/// space; it is derived by clients, never stored.
#[derive(Debug, Serialize, ToSchema)]
pub struct UserView {
    pub id: Uuid,
    pub email: String,
    /// Never empty.
    pub first_name: String,
    /// May be empty.
    pub last_name: String,
    pub role: RoleView,
    /// Where to load the profile picture from, or null for the default
    /// picture. The URL changes whenever the picture does, so it can be cached.
    #[schema(required = true)]
    pub avatar_url: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

/// The URL of a user's profile picture as of `updated_at`.
pub fn avatar_url(user: model::UserId, updated_at: OffsetDateTime) -> String {
    format!(
        "/api/v1/users/{user}/avatar?v={}",
        updated_at.unix_timestamp_nanos() / 1_000_000
    )
}

impl From<&model::User> for UserView {
    fn from(u: &model::User) -> Self {
        Self {
            id: u.id.as_uuid(),
            email: u.email.to_string(),
            first_name: u.first_name.clone(),
            last_name: u.last_name.clone(),
            role: u.role.into(),
            avatar_url: u.avatar_updated_at.map(|at| avatar_url(u.id, at)),
            created_at: u.created_at,
        }
    }
}
