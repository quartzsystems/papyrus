// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Passwords stored for an organization, their folders, and how strong a
//! password is.

use time::OffsetDateTime;

use crate::{OrganizationId, UserId, ValidationError};

/// The longest password, folder or category name, in characters.
pub const MAX_PASSWORD_NAME_CHARS: usize = 200;
/// The longest folder name, in characters.
pub const MAX_FOLDER_NAME_CHARS: usize = 100;
/// The longest username, URL or category, in characters.
pub const MAX_PASSWORD_FIELD_CHARS: usize = 500;
/// The longest name on the Admin list of password categories, in characters.
pub const MAX_PASSWORD_CATEGORY_CHARS: usize = 50;
/// The longest notes, in characters.
pub const MAX_PASSWORD_NOTES_CHARS: usize = 10_000;
/// The longest stored password, in bytes.
pub const MAX_STORED_PASSWORD_BYTES: usize = 4096;

/// What a password is for: a general one stands on its own; an embedded one
/// was made in a document and belongs to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordKind {
    General,
    Embedded,
}

impl PasswordKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Embedded => "embedded",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "general" => Some(Self::General),
            "embedded" => Some(Self::Embedded),
            _ => None,
        }
    }
}

/// Who may see a stored password, on top of access to its organization.
/// Administrators and the password's creator always may.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordAccess {
    /// Everyone with access to the organization.
    Organization,
    /// The users and groups given.
    Specific,
    /// Only its creator.
    Private,
}

impl PasswordAccess {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Organization => "organization",
            Self::Specific => "specific",
            Self::Private => "private",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "organization" => Some(Self::Organization),
            "specific" => Some(Self::Specific),
            "private" => Some(Self::Private),
            _ => None,
        }
    }
}

/// A stored password, without its secret values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredPassword {
    pub id: uuid::Uuid,
    pub short_id: i64,
    pub organization_id: OrganizationId,
    pub folder_id: Option<uuid::Uuid>,
    pub name: String,
    pub username: String,
    pub url: String,
    pub kind: PasswordKind,
    /// The document an embedded password belongs to.
    pub document_id: Option<uuid::Uuid>,
    pub category: String,
    /// Notes are stored, sealed like the value.
    pub has_notes: bool,
    pub access: PasswordAccess,
    /// Who created it; `None` once that account is gone.
    pub created_by: Option<UserId>,
    pub has_password: bool,
    pub has_otp: bool,
    /// The [`Strength`] score of the password when it was saved.
    pub strength: Option<u8>,
    pub password_changed_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub archived_at: Option<OffsetDateTime>,
}

impl StoredPassword {
    pub fn is_archived(&self) -> bool {
        self.archived_at.is_some()
    }
}

/// The plain fields of a password, validated and trimmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasswordFields {
    pub name: String,
    pub username: String,
    pub url: String,
    pub category: String,
    pub notes: String,
}

impl PasswordFields {
    pub fn new(
        name: &str,
        username: &str,
        url: &str,
        category: &str,
        notes: &str,
    ) -> Result<Self, ValidationError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(ValidationError::new("name", "must not be empty"));
        }
        too_long("name", name, MAX_PASSWORD_NAME_CHARS)?;
        // Usernames may matter to the character, spaces included.
        too_long("username", username, MAX_PASSWORD_FIELD_CHARS)?;
        let url = url.trim();
        too_long("url", url, MAX_PASSWORD_FIELD_CHARS)?;
        if !is_safe_url(url) {
            return Err(ValidationError::new(
                "url",
                "must be a web address (http or https)",
            ));
        }
        let category = category.trim();
        too_long("category", category, MAX_PASSWORD_FIELD_CHARS)?;
        too_long("notes", notes, MAX_PASSWORD_NOTES_CHARS)?;
        Ok(Self {
            name: name.to_owned(),
            username: username.to_owned(),
            url: url.to_owned(),
            category: category.to_owned(),
            notes: notes.to_owned(),
        })
    }
}

/// A valid folder name, trimmed.
pub fn password_folder_name(name: &str) -> Result<String, ValidationError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ValidationError::new("name", "must not be empty"));
    }
    too_long("name", name, MAX_FOLDER_NAME_CHARS)?;
    Ok(name.to_owned())
}

/// A valid name for the Admin list of password categories, trimmed.
pub fn password_category_name(name: &str) -> Result<String, ValidationError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ValidationError::new("name", "must not be empty"));
    }
    too_long("name", name, MAX_PASSWORD_CATEGORY_CHARS)?;
    Ok(name.to_owned())
}

/// A password value to store: at most [`MAX_STORED_PASSWORD_BYTES`].
pub fn check_stored_password(value: &str) -> Result<(), ValidationError> {
    if value.len() > MAX_STORED_PASSWORD_BYTES {
        return Err(ValidationError::new(
            "password",
            format!("must be at most {MAX_STORED_PASSWORD_BYTES} bytes"),
        ));
    }
    Ok(())
}

fn too_long(field: &'static str, value: &str, max: usize) -> Result<(), ValidationError> {
    if value.chars().count() > max {
        return Err(ValidationError::new(
            field,
            format!("must be at most {max} characters"),
        ));
    }
    Ok(())
}

/// Empty, an `http(s)://` address, or one without a scheme (such as
/// `portal.example.com` or `host:8443/admin`): never `javascript:` and the like.
pub fn is_safe_url(url: &str) -> bool {
    if url.is_empty() {
        return true;
    }
    if url.chars().any(char::is_control) {
        return false;
    }
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return true;
    }
    if lower.contains("://") || lower.starts_with("//") {
        return false;
    }
    // Before the first slash, a colon is only a port.
    let head = lower.split(['/', '?', '#']).next().unwrap_or("");
    match head.split_once(':') {
        None => true,
        Some((_, port)) => !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()),
    }
}

/// How hard a password is to guess, from 0 (very weak) to 4 (very strong).
///
/// An estimate of its entropy: the characters' pool size raised to its length,
/// where repeated characters, runs (`abc`, `321`) and common words count for
/// little. The web app has the same rule in `passwordStrength.ts`, for the
/// meter while typing; both are tested against the same examples.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Strength(pub u8);

impl Strength {
    pub const VERY_WEAK: Self = Self(0);
    pub const VERY_STRONG: Self = Self(4);

    pub fn of(password: &str) -> Self {
        let bits = entropy_bits(password);
        Self(match bits {
            b if b < 28.0 => 0,
            b if b < 36.0 => 1,
            b if b < 60.0 => 2,
            b if b < 80.0 => 3,
            _ => 4,
        })
    }
}

/// Common passwords and words: a password containing one counts it as a
/// single character.
const COMMON: &[&str] = &[
    "password", "passw0rd", "qwerty", "letmein", "welcome", "admin", "login", "iloveyou", "monkey",
    "dragon", "master", "sunshine", "princess", "football", "baseball", "shadow", "superman",
    "trustno1", "changeme", "secret", "default", "summer", "winter", "spring", "autumn", "abc123",
    "123456", "111111", "000000",
];

fn entropy_bits(password: &str) -> f64 {
    let chars: Vec<char> = password.chars().collect();
    if chars.is_empty() {
        return 0.0;
    }
    let (mut lower, mut upper, mut digit, mut symbol, mut other) =
        (false, false, false, false, false);
    for c in &chars {
        match c {
            'a'..='z' => lower = true,
            'A'..='Z' => upper = true,
            '0'..='9' => digit = true,
            c if c.is_ascii() => symbol = true,
            _ => other = true,
        }
    }
    let pool = [
        (lower, 26),
        (upper, 26),
        (digit, 10),
        (symbol, 33),
        (other, 100),
    ]
    .iter()
    .filter(|(on, _)| *on)
    .map(|(_, n)| *n)
    .sum::<u32>();

    // Common words count as one character each.
    let lowered: Vec<char> = password.to_lowercase().chars().collect();
    let mut counted = vec![true; chars.len()];
    if lowered.len() == chars.len() {
        for word in COMMON {
            let w: Vec<char> = word.chars().collect();
            let mut i = 0;
            while i + w.len() <= lowered.len() {
                if lowered[i..i + w.len()] == w[..] {
                    for c in counted.iter_mut().skip(i + 1).take(w.len() - 1) {
                        *c = false;
                    }
                    i += w.len();
                } else {
                    i += 1;
                }
            }
        }
    }

    // A character repeating the previous one counts a quarter; one continuing
    // a run (`ab`, `21`) counts half.
    let mut length = 0.0;
    for (i, c) in chars.iter().enumerate() {
        if !counted[i] {
            continue;
        }
        let diff = if i == 0 {
            None
        } else {
            Some(i64::from(u32::from(*c)) - i64::from(u32::from(chars[i - 1])))
        };
        length += match diff {
            Some(0) => 0.25,
            Some(1 | -1) => 0.5,
            _ => 1.0,
        };
    }
    length * f64::from(pool).log2()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same examples as `passwordStrength.test.ts`.
    pub(crate) const EXAMPLES: &[(&str, u8)] = &[
        ("", 0),
        ("aaaaaaaaaaaa", 0),
        ("password", 0),
        ("Password1", 0),
        ("abcdefgh", 0),
        ("correcthorse", 2),
        ("Tr0ub4dor&3", 3),
        ("correct horse battery staple", 4),
        ("x7#Lq9!vR2@m", 3),
        ("summer2024", 0),
    ];

    #[test]
    fn strength_examples() {
        for (password, score) in EXAMPLES {
            assert_eq!(
                Strength::of(password).0,
                *score,
                "{password:?}: {} bits",
                entropy_bits(password)
            );
        }
    }

    #[test]
    fn urls_are_web_addresses_only() {
        for ok in [
            "",
            "https://portal.example.com/login",
            "HTTP://x",
            "portal.example.com",
            "10.0.0.1:8443/admin",
            "host:8080",
        ] {
            assert!(is_safe_url(ok), "{ok}");
        }
        for bad in [
            "javascript:alert(1)",
            "data:text/html,hi",
            "ftp://x",
            "//evil.example",
            "vbscript:x",
            "https://x\n",
            "mailto:a@b",
        ] {
            assert!(!is_safe_url(bad), "{bad}");
        }
    }

    #[test]
    fn fields_are_trimmed_and_checked() {
        let f =
            PasswordFields::new("  Router  ", " admin ", " 10.0.0.1 ", " Network ", "n").unwrap();
        assert_eq!(f.name, "Router");
        assert_eq!(f.username, " admin ");
        assert_eq!(f.url, "10.0.0.1");
        assert_eq!(f.category, "Network");
        assert_eq!(
            PasswordFields::new(" ", "", "", "", "").unwrap_err().field,
            "name"
        );
        assert_eq!(
            PasswordFields::new("x", "", "javascript:x", "", "")
                .unwrap_err()
                .field,
            "url"
        );
        assert!(password_folder_name("  ").is_err());
        assert_eq!(password_folder_name(" Servers ").unwrap(), "Servers");
        assert_eq!(password_category_name(" Network ").unwrap(), "Network");
        assert!(password_category_name(" ").is_err());
        assert!(password_category_name(&"x".repeat(MAX_PASSWORD_CATEGORY_CHARS + 1)).is_err());
        assert!(check_stored_password(&"x".repeat(MAX_STORED_PASSWORD_BYTES + 1)).is_err());
    }
}
