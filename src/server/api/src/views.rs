// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Wire representations of domain types. Domain types stay free of serde and
//! OpenAPI concerns; these are what the API sends.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

/// Instance-wide role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum RoleView {
    Admin,
    Member,
}

impl From<RoleView> for model::Role {
    fn from(r: RoleView) -> Self {
        match r {
            RoleView::Admin => Self::Admin,
            RoleView::Member => Self::Member,
        }
    }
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
    /// A random nine-digit number, unique among users, for short addresses
    /// in the web app; the API itself takes `id`.
    pub short_id: i64,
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
    /// When the user last signed in; null if never.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub last_login_at: Option<OffsetDateTime>,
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
            short_id: u.short_id,
            email: u.email.to_string(),
            first_name: u.first_name.clone(),
            last_name: u.last_name.clone(),
            role: u.role.into(),
            avatar_url: u.avatar_updated_at.map(|at| avatar_url(u.id, at)),
            last_login_at: u.last_login_at,
            created_at: u.created_at,
        }
    }
}
