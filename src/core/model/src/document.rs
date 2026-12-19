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
}
