// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use time::OffsetDateTime;

use crate::{OrganizationId, ValidationError};

const NAME_MAX: usize = 200;
const SHORT_NAME_MAX: usize = 32;

/// A client organization: the tenant that owns assets, documents and secrets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Organization {
    pub id: OrganizationId,
    pub name: String,
    pub short_name: Option<String>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub archived_at: Option<OffsetDateTime>,
}

impl Organization {
    pub fn is_archived(&self) -> bool {
        self.archived_at.is_some()
    }
}

/// Validated input for creating an organization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewOrganization {
    pub name: String,
    pub short_name: Option<String>,
}

impl NewOrganization {
    pub fn new(name: &str, short_name: Option<&str>) -> Result<Self, ValidationError> {
        Ok(Self {
            name: validate_name(name)?,
            short_name: validate_short_name(short_name)?,
        })
    }
}

/// Validated partial update. `None` leaves a field unchanged; for `short_name`,
/// `Some(None)` clears it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OrganizationPatch {
    pub name: Option<String>,
    pub short_name: Option<Option<String>>,
}

impl OrganizationPatch {
    pub fn new(
        name: Option<&str>,
        short_name: Option<Option<&str>>,
    ) -> Result<Self, ValidationError> {
        Ok(Self {
            name: name.map(validate_name).transpose()?,
            short_name: short_name.map(validate_short_name).transpose()?,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.name.is_none() && self.short_name.is_none()
    }

    /// The organization after applying this patch.
    pub fn apply(&self, org: &Organization) -> Organization {
        let mut next = org.clone();
        if let Some(name) = &self.name {
            next.name.clone_from(name);
        }
        if let Some(short_name) = &self.short_name {
            next.short_name.clone_from(short_name);
        }
        next
    }
}

fn validate_name(name: &str) -> Result<String, ValidationError> {
    let name = name.trim();
    let len = name.chars().count();
    if len == 0 || len > NAME_MAX {
        return Err(ValidationError::new(
            "name",
            format!("must be 1 to {NAME_MAX} characters"),
        ));
    }
    Ok(name.to_owned())
}

fn validate_short_name(short_name: Option<&str>) -> Result<Option<String>, ValidationError> {
    let Some(s) = short_name.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if s.chars().count() > SHORT_NAME_MAX {
        return Err(ValidationError::new(
            "short_name",
            format!("must be at most {SHORT_NAME_MAX} characters"),
        ));
    }
    Ok(Some(s.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_trimmed_and_bounded() {
        let o = NewOrganization::new("  Acme Corp ", Some(" ACME ")).unwrap();
        assert_eq!(o.name, "Acme Corp");
        assert_eq!(o.short_name.as_deref(), Some("ACME"));
        assert!(NewOrganization::new("   ", None).is_err());
        assert!(NewOrganization::new(&"x".repeat(201), None).is_err());
        assert!(NewOrganization::new("ok", Some(&"x".repeat(33))).is_err());
    }

    #[test]
    fn blank_short_name_means_none() {
        let o = NewOrganization::new("Acme", Some("  ")).unwrap();
        assert_eq!(o.short_name, None);
    }

    #[test]
    fn patch_applies_only_given_fields() {
        let org = Organization {
            id: OrganizationId::new(),
            name: "Acme".into(),
            short_name: Some("AC".into()),
            created_at: OffsetDateTime::UNIX_EPOCH,
            updated_at: OffsetDateTime::UNIX_EPOCH,
            archived_at: None,
        };
        let p = OrganizationPatch::new(Some("Acme Ltd"), None).unwrap();
        let next = p.apply(&org);
        assert_eq!(next.name, "Acme Ltd");
        assert_eq!(next.short_name.as_deref(), Some("AC"));

        let clear = OrganizationPatch::new(None, Some(None)).unwrap();
        assert_eq!(clear.apply(&org).short_name, None);
        assert!(OrganizationPatch::default().is_empty());
        assert!(OrganizationPatch::new(Some(""), None).is_err());
    }
}
