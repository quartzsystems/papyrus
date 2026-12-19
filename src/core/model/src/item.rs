// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The kinds of item an organization documents, which attachments and related
//! items refer to, and what an attachment may be.

use crate::ValidationError;

/// A kind of documented item. Passwords, locations and documents exist so
/// far; configurations, contacts and vendors join as they are built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemType {
    Password,
    Location,
    Document,
}

impl ItemType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Password => "password",
            Self::Location => "location",
            Self::Document => "document",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "password" => Some(Self::Password),
            "location" => Some(Self::Location),
            "document" => Some(Self::Document),
            _ => None,
        }
    }
}

/// The largest attachment, in bytes: 512 MiB.
pub const MAX_ATTACHMENT_BYTES: u64 = 512 * 1024 * 1024;
/// The longest attachment file name, in characters.
pub const MAX_ATTACHMENT_NAME_CHARS: usize = 255;

/// An attachment's file name as given by the browser, reduced to its last
/// path part, without control characters; refused if nothing is left.
pub fn attachment_name(raw: &str) -> Result<String, ValidationError> {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or(raw);
    let name: String = base.chars().filter(|c| !c.is_control()).collect();
    let name = name.trim();
    if name.is_empty() || name == "." || name == ".." {
        return Err(ValidationError::new("name", "must name the file"));
    }
    if name.chars().count() > MAX_ATTACHMENT_NAME_CHARS {
        return Err(ValidationError::new(
            "name",
            format!("must be at most {MAX_ATTACHMENT_NAME_CHARS} characters"),
        ));
    }
    Ok(name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_types_round_trip() {
        assert_eq!(ItemType::parse("password"), Some(ItemType::Password));
        assert_eq!(ItemType::Password.as_str(), "password");
        assert_eq!(ItemType::parse("location"), Some(ItemType::Location));
        assert_eq!(ItemType::parse("document"), Some(ItemType::Document));
        assert_eq!(ItemType::parse("contact"), None);
    }

    #[test]
    fn attachment_names_lose_paths_and_control_characters() {
        assert_eq!(attachment_name("report.pdf").unwrap(), "report.pdf");
        assert_eq!(
            attachment_name("C:\\Users\\me\\a b.txt").unwrap(),
            "a b.txt"
        );
        assert_eq!(attachment_name("../../etc/passwd").unwrap(), "passwd");
        assert_eq!(
            attachment_name("bad\u{0}\nname.txt").unwrap(),
            "badname.txt"
        );
        assert!(attachment_name("").is_err());
        assert!(attachment_name("dir/").is_err());
        assert!(attachment_name("..").is_err());
        assert!(attachment_name(&"x".repeat(256)).is_err());
        assert!(attachment_name(&"x".repeat(255)).is_ok());
    }
}
