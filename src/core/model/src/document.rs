// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Documents of an organization.

use crate::ValidationError;

/// The longest document name, in characters.
pub const MAX_DOCUMENT_NAME_CHARS: usize = 200;

/// A valid document name, trimmed.
pub fn document_name(name: &str) -> Result<String, ValidationError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ValidationError::new("name", "must not be empty"));
    }
    if name.chars().count() > MAX_DOCUMENT_NAME_CHARS {
        return Err(ValidationError::new(
            "name",
            format!("must be at most {MAX_DOCUMENT_NAME_CHARS} characters"),
        ));
    }
    Ok(name.to_owned())
}

/// The longest document status name, in characters.
pub const MAX_DOCUMENT_STATUS_CHARS: usize = 50;

/// The colors a document status's dot can have: names of the web UI's
/// palette, so a status follows the theme rather than fixing a shade.
pub const DOCUMENT_STATUS_COLORS: &[&str] = &[
    "gray", "red", "pink", "grape", "violet", "indigo", "blue", "cyan", "teal", "green", "lime",
    "yellow", "orange",
];

/// A valid document status name, trimmed.
pub fn document_status_name(name: &str) -> Result<String, ValidationError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ValidationError::new("name", "must not be empty"));
    }
    if name.chars().count() > MAX_DOCUMENT_STATUS_CHARS {
        return Err(ValidationError::new(
            "name",
            format!("must be at most {MAX_DOCUMENT_STATUS_CHARS} characters"),
        ));
    }
    Ok(name.to_owned())
}

/// One of [`DOCUMENT_STATUS_COLORS`].
pub fn document_status_color(color: &str) -> Result<String, ValidationError> {
    if DOCUMENT_STATUS_COLORS.contains(&color) {
        Ok(color.to_owned())
    } else {
        Err(ValidationError::new(
            "color",
            format!("must be one of {}", DOCUMENT_STATUS_COLORS.join(", ")),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn document_names_are_trimmed_and_bounded() {
        assert_eq!(document_name(" Runbook ").unwrap(), "Runbook");
        assert!(document_name("  ").is_err());
        assert!(document_name(&"x".repeat(MAX_DOCUMENT_NAME_CHARS)).is_ok());
        assert!(document_name(&"x".repeat(MAX_DOCUMENT_NAME_CHARS + 1)).is_err());
    }

    #[test]
    fn document_statuses_have_a_name_and_a_palette_color() {
        assert_eq!(document_status_name(" Draft ").unwrap(), "Draft");
        assert!(document_status_name(" ").is_err());
        assert!(document_status_name(&"x".repeat(MAX_DOCUMENT_STATUS_CHARS + 1)).is_err());
        assert_eq!(document_status_color("green").unwrap(), "green");
        assert!(document_status_color("#00ff00").is_err());
        assert!(document_status_color("Green").is_err());
    }
}
