// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

use time::OffsetDateTime;

use crate::{
    LocationId, OrganizationId, OrganizationStatusId, OrganizationTypeId, ValidationError,
};

const NAME_MAX: usize = 200;
const SHORT_NAME_MAX: usize = 32;
/// The longest organization description, in characters.
pub const MAX_ORGANIZATION_DESCRIPTION_CHARS: usize = 2000;
/// The longest organization type or status name, in characters.
pub const MAX_ORGANIZATION_LABEL_CHARS: usize = 50;

/// A client organization: the tenant that owns assets, documents and secrets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Organization {
    pub id: OrganizationId,
    pub short_id: i64,
    pub name: String,
    pub short_name: Option<String>,
    pub type_id: Option<OrganizationTypeId>,
    pub status_id: Option<OrganizationStatusId>,
    pub description: String,
    /// When the logo was last set; `None` without a logo.
    pub logo_updated_at: Option<OffsetDateTime>,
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
    pub type_id: Option<OrganizationTypeId>,
    pub status_id: Option<OrganizationStatusId>,
    pub description: String,
}

impl NewOrganization {
    pub fn new(name: &str, short_name: Option<&str>) -> Result<Self, ValidationError> {
        Ok(Self {
            name: validate_name(name)?,
            short_name: validate_short_name(short_name)?,
            type_id: None,
            status_id: None,
            description: String::new(),
        })
    }

    /// Sets the type, status and description.
    pub fn with_details(
        mut self,
        type_id: Option<OrganizationTypeId>,
        status_id: Option<OrganizationStatusId>,
        description: &str,
    ) -> Result<Self, ValidationError> {
        self.type_id = type_id;
        self.status_id = status_id;
        self.description = validate_description(description)?;
        Ok(self)
    }
}

/// Validated partial update. `None` leaves a field unchanged; for the optional
/// fields, `Some(None)` clears it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OrganizationPatch {
    pub name: Option<String>,
    pub short_name: Option<Option<String>>,
    pub type_id: Option<Option<OrganizationTypeId>>,
    pub status_id: Option<Option<OrganizationStatusId>>,
    pub description: Option<String>,
}

impl OrganizationPatch {
    pub fn new(
        name: Option<&str>,
        short_name: Option<Option<&str>>,
    ) -> Result<Self, ValidationError> {
        Ok(Self {
            name: name.map(validate_name).transpose()?,
            short_name: short_name.map(validate_short_name).transpose()?,
            ..Self::default()
        })
    }

    /// Also changes the type, status or description, where given.
    pub fn with_details(
        mut self,
        type_id: Option<Option<OrganizationTypeId>>,
        status_id: Option<Option<OrganizationStatusId>>,
        description: Option<&str>,
    ) -> Result<Self, ValidationError> {
        self.type_id = type_id;
        self.status_id = status_id;
        self.description = description.map(validate_description).transpose()?;
        Ok(self)
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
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
        if let Some(type_id) = self.type_id {
            next.type_id = type_id;
        }
        if let Some(status_id) = self.status_id {
            next.status_id = status_id;
        }
        if let Some(description) = &self.description {
            next.description.clone_from(description);
        }
        next
    }
}

/// An organization type or status, such as Client or Active.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrganizationLabel<Id> {
    pub id: Id,
    pub name: String,
}

/// An organization type.
pub type OrganizationType = OrganizationLabel<OrganizationTypeId>;
/// An organization status.
pub type OrganizationStatus = OrganizationLabel<OrganizationStatusId>;

/// Checks and trims the name of a new organization type or status.
pub fn organization_label_name(name: &str) -> Result<String, ValidationError> {
    let name = name.trim();
    let len = name.chars().count();
    if len == 0 || len > MAX_ORGANIZATION_LABEL_CHARS {
        return Err(ValidationError::new(
            "name",
            format!("must be 1 to {MAX_ORGANIZATION_LABEL_CHARS} characters"),
        ));
    }
    Ok(name.to_owned())
}

/// One of an organization's sites.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub id: LocationId,
    pub organization_id: OrganizationId,
    pub is_primary: bool,
    pub address: Address,
}

/// A location's name and postal address, checked and trimmed. Blank optional
/// fields are empty strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    pub name: String,
    pub address_1: String,
    pub address_2: String,
    pub city: String,
    pub region: String,
    pub postal_code: String,
    /// ISO 3166-1 alpha-2 code, such as `US`.
    pub country: Option<String>,
}

/// An address as given, before it is checked.
#[derive(Debug, Clone, Copy, Default)]
pub struct AddressInput<'a> {
    pub name: &'a str,
    pub address_1: &'a str,
    pub address_2: &'a str,
    pub city: &'a str,
    pub region: &'a str,
    pub postal_code: &'a str,
    pub country: Option<&'a str>,
}

impl Address {
    pub fn new(input: AddressInput<'_>) -> Result<Self, ValidationError> {
        let required = |field: &'static str, value: &str, max: usize| {
            let value = value.trim();
            let len = value.chars().count();
            if len == 0 || len > max {
                return Err(ValidationError::new(
                    field,
                    format!("must be 1 to {max} characters"),
                ));
            }
            Ok(value.to_owned())
        };
        let optional = |field: &'static str, value: &str, max: usize| {
            let value = value.trim();
            if value.chars().count() > max {
                return Err(ValidationError::new(
                    field,
                    format!("must be at most {max} characters"),
                ));
            }
            Ok(value.to_owned())
        };
        let country = match input.country.map(str::trim).filter(|c| !c.is_empty()) {
            None => None,
            Some(c) if c.len() == 2 && c.bytes().all(|b| b.is_ascii_alphabetic()) => {
                Some(c.to_ascii_uppercase())
            }
            Some(_) => {
                return Err(ValidationError::new(
                    "country",
                    "must be a two-letter country code",
                ));
            }
        };
        Ok(Self {
            name: required("name", input.name, 100)?,
            address_1: required("address_1", input.address_1, 200)?,
            address_2: optional("address_2", input.address_2, 200)?,
            city: optional("city", input.city, 100)?,
            region: optional("region", input.region, 100)?,
            postal_code: optional("postal_code", input.postal_code, 20)?,
            country,
        })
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

fn validate_description(description: &str) -> Result<String, ValidationError> {
    let description = description.trim();
    if description.chars().count() > MAX_ORGANIZATION_DESCRIPTION_CHARS {
        return Err(ValidationError::new(
            "description",
            format!("must be at most {MAX_ORGANIZATION_DESCRIPTION_CHARS} characters"),
        ));
    }
    Ok(description.to_owned())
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
            short_id: 123_456_789,
            name: "Acme".into(),
            short_name: Some("AC".into()),
            type_id: None,
            status_id: None,
            description: String::new(),
            logo_updated_at: None,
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

    #[test]
    fn details_are_checked_and_patched() {
        let t = OrganizationTypeId::new();
        let o = NewOrganization::new("Acme", None)
            .unwrap()
            .with_details(Some(t), None, "  Widgets  ")
            .unwrap();
        assert_eq!(o.type_id, Some(t));
        assert_eq!(o.description, "Widgets");
        assert!(
            NewOrganization::new("Acme", None)
                .unwrap()
                .with_details(None, None, &"x".repeat(2001))
                .is_err()
        );
        let p = OrganizationPatch::default()
            .with_details(Some(None), None, None)
            .unwrap();
        assert!(!p.is_empty());
    }

    #[test]
    fn labels_are_trimmed_and_bounded() {
        assert_eq!(organization_label_name(" Client ").unwrap(), "Client");
        assert!(organization_label_name(" ").is_err());
        assert!(organization_label_name(&"x".repeat(51)).is_err());
    }

    #[test]
    fn addresses_need_a_name_and_first_line() {
        let a = Address::new(AddressInput {
            name: " Head office ",
            address_1: "1 Main St",
            country: Some("us"),
            ..AddressInput::default()
        })
        .unwrap();
        assert_eq!(a.name, "Head office");
        assert_eq!(a.country.as_deref(), Some("US"));
        assert!(
            Address::new(AddressInput {
                name: "HQ",
                ..AddressInput::default()
            })
            .is_err()
        );
        assert!(
            Address::new(AddressInput {
                name: "HQ",
                address_1: "1 Main St",
                country: Some("USA"),
                ..AddressInput::default()
            })
            .is_err()
        );
    }
}
