// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::{UserId, ValidationError};

/// Instance-wide role. Per-organization access groups arrive in a later milestone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Full access, including instance administration.
    Admin,
    /// Regular user.
    Member,
}

impl Role {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Member => "member",
        }
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Role {
    type Err = ValidationError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "admin" => Ok(Self::Admin),
            "member" => Ok(Self::Member),
            other => Err(ValidationError::new(
                "role",
                format!("unknown role '{other}'"),
            )),
        }
    }
}

/// A normalized e-mail address: trimmed and lower-cased.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Email(String);

impl Email {
    pub fn parse(input: &str) -> Result<Self, ValidationError> {
        let s = input.trim().to_lowercase();
        let valid = s.len() <= 254
            && !s.chars().any(char::is_whitespace)
            && match s.split_once('@') {
                Some((local, domain)) => {
                    !local.is_empty() && !domain.is_empty() && !domain.contains('@')
                }
                None => false,
            };
        if valid {
            Ok(Self(s))
        } else {
            Err(ValidationError::new("email", "not a valid e-mail address"))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Email {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A user account. The password hash never leaves the `db` and `authn` layers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub id: UserId,
    /// A random nine-digit number, unique among users, for short addresses
    /// in the web app.
    pub short_id: i64,
    pub email: Email,
    pub first_name: String,
    /// May be empty.
    pub last_name: String,
    pub role: Role,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub archived_at: Option<OffsetDateTime>,
    /// When the profile picture was last set; `None` without one, which means
    /// the default picture.
    pub avatar_updated_at: Option<OffsetDateTime>,
    /// When the user last signed in; `None` if never.
    pub last_login_at: Option<OffsetDateTime>,
}

impl User {
    pub fn is_active(&self) -> bool {
        self.archived_at.is_none()
    }
}

/// Longest first or last name, in characters.
pub const MAX_NAME_CHARS: usize = 100;

/// A user's first and last name, trimmed. The first name is required; the last
/// name may be empty. The full name is derived, never stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonName {
    pub first: String,
    pub last: String,
}

impl PersonName {
    pub fn new(first: &str, last: &str) -> Result<Self, ValidationError> {
        let first = first.trim();
        let last = last.trim();
        if first.is_empty() || first.chars().count() > MAX_NAME_CHARS {
            return Err(ValidationError::new(
                "first_name",
                format!("must be 1 to {MAX_NAME_CHARS} characters"),
            ));
        }
        if last.chars().count() > MAX_NAME_CHARS {
            return Err(ValidationError::new(
                "last_name",
                format!("must be at most {MAX_NAME_CHARS} characters"),
            ));
        }
        Ok(Self {
            first: first.to_owned(),
            last: last.to_owned(),
        })
    }
}

/// Input for creating a user; validated on construction.
#[derive(Debug, Clone)]
pub struct NewUser {
    pub email: Email,
    pub name: PersonName,
    pub role: Role,
}

impl NewUser {
    pub fn new(
        email: &str,
        first_name: &str,
        last_name: &str,
        role: Role,
    ) -> Result<Self, ValidationError> {
        Ok(Self {
            email: Email::parse(email)?,
            name: PersonName::new(first_name, last_name)?,
            role,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_is_normalized() {
        assert_eq!(
            Email::parse("  Alice@Example.COM ").unwrap().as_str(),
            "alice@example.com"
        );
    }

    #[test]
    fn invalid_emails_are_rejected() {
        for bad in [
            "",
            "alice",
            "@example.com",
            "alice@",
            "a b@example.com",
            "a@b@c",
        ] {
            assert!(Email::parse(bad).is_err(), "{bad:?} should be rejected");
        }
    }

    #[test]
    fn roles_parse_and_print() {
        assert_eq!("admin".parse::<Role>().unwrap(), Role::Admin);
        assert_eq!(Role::Member.to_string(), "member");
        assert!("root".parse::<Role>().is_err());
    }

    #[test]
    fn new_user_requires_a_first_name() {
        assert!(NewUser::new("a@b.c", "  ", "Smith", Role::Admin).is_err());
        let u = NewUser::new("A@B.C", " Alice ", " Smith ", Role::Admin).unwrap();
        assert_eq!(u.name.first, "Alice");
        assert_eq!(u.name.last, "Smith");
        assert_eq!(u.email.as_str(), "a@b.c");
    }

    #[test]
    fn last_name_may_be_empty_but_not_too_long() {
        let u = NewUser::new("a@b.c", "Alice", "   ", Role::Member).unwrap();
        assert_eq!(u.name.last, "");
        let long = "x".repeat(MAX_NAME_CHARS + 1);
        assert!(PersonName::new("Alice", &long).is_err());
        assert!(PersonName::new(&long, "").is_err());
    }
}
