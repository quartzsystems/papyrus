// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Instance settings.

use serde::{Deserialize, Serialize};

use crate::ValidationError;

/// The shortest minimum length a policy may set.
pub const MIN_PASSWORD_LENGTH: u16 = 8;
/// The longest minimum length a policy may set.
pub const MAX_PASSWORD_LENGTH: u16 = 128;
/// The default minimum length.
pub const DEFAULT_PASSWORD_LENGTH: u16 = 12;

/// What a new password must contain. Stored as JSON; missing fields take their
/// defaults, so older documents keep working.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PasswordPolicy {
    /// In characters, from [`MIN_PASSWORD_LENGTH`] to [`MAX_PASSWORD_LENGTH`].
    pub min_length: u16,
    /// At least one letter from A to Z.
    pub require_uppercase: bool,
    /// At least one letter from a to z.
    pub require_lowercase: bool,
    /// At least one digit from 0 to 9.
    pub require_digit: bool,
    /// At least one character that is not a letter or digit.
    pub require_symbol: bool,
}

impl Default for PasswordPolicy {
    fn default() -> Self {
        Self {
            min_length: DEFAULT_PASSWORD_LENGTH,
            require_uppercase: false,
            require_lowercase: false,
            require_digit: false,
            require_symbol: false,
        }
    }
}

impl PasswordPolicy {
    /// Checks the policy's own values.
    pub fn validate(&self) -> Result<(), ValidationError> {
        if !(MIN_PASSWORD_LENGTH..=MAX_PASSWORD_LENGTH).contains(&self.min_length) {
            return Err(ValidationError::new(
                "min_length",
                format!("must be from {MIN_PASSWORD_LENGTH} to {MAX_PASSWORD_LENGTH}"),
            ));
        }
        Ok(())
    }

    /// Checks a new password against the policy. The message names every rule
    /// the password breaks.
    pub fn check(&self, password: &str) -> Result<(), ValidationError> {
        let mut missing = Vec::new();
        if password.chars().count() < usize::from(self.min_length) {
            missing.push(format!("at least {} characters", self.min_length));
        }
        let has = |f: fn(char) -> bool| password.chars().any(f);
        if self.require_uppercase && !has(char::is_uppercase) {
            missing.push("an uppercase letter".to_owned());
        }
        if self.require_lowercase && !has(char::is_lowercase) {
            missing.push("a lowercase letter".to_owned());
        }
        if self.require_digit && !has(|c| c.is_ascii_digit()) {
            missing.push("a digit".to_owned());
        }
        if self.require_symbol && !has(|c| !c.is_alphanumeric() && !c.is_whitespace()) {
            missing.push("a symbol".to_owned());
        }
        if missing.is_empty() {
            Ok(())
        } else {
            Err(ValidationError::new(
                "password",
                format!("must contain {}", join(&missing)),
            ))
        }
    }
}

/// "a", "a and b", "a, b and c".
fn join(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// A session unused this long ends, unless the instance sets otherwise.
pub const DEFAULT_IDLE_TIMEOUT_MINUTES: u16 = 30;
/// The idle timeouts an administrator may choose: five minutes to 12 hours,
/// the absolute session lifetime.
pub const IDLE_TIMEOUT_MINUTES_RANGE: std::ops::RangeInclusive<u16> = 5..=720;

/// The `security` settings: sign-in and password rules for everyone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SecuritySettings {
    /// Every user must use a second factor; those without one must set it up
    /// before they can do anything else.
    pub require_mfa: bool,
    pub password_policy: PasswordPolicy,
    /// A session not used for this many minutes ends.
    pub idle_timeout_minutes: u16,
}

impl Default for SecuritySettings {
    fn default() -> Self {
        Self {
            require_mfa: false,
            password_policy: PasswordPolicy::default(),
            idle_timeout_minutes: DEFAULT_IDLE_TIMEOUT_MINUTES,
        }
    }
}

impl SecuritySettings {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if !IDLE_TIMEOUT_MINUTES_RANGE.contains(&self.idle_timeout_minutes) {
            return Err(ValidationError::new(
                "idle_timeout_minutes",
                format!(
                    "must be from {} to {} minutes",
                    IDLE_TIMEOUT_MINUTES_RANGE.start(),
                    IDLE_TIMEOUT_MINUTES_RANGE.end()
                ),
            ));
        }
        self.password_policy.validate()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_old_rule() {
        let p = PasswordPolicy::default();
        assert!(p.check("twelve chars").is_ok());
        assert!(p.check("eleven char").is_err());
        let s: SecuritySettings = serde_json::from_str("{}").unwrap();
        assert_eq!(s, SecuritySettings::default());
        let s: SecuritySettings = serde_json::from_str(r#"{"require_mfa": true}"#).unwrap();
        assert!(s.require_mfa);
        assert_eq!(s.password_policy, PasswordPolicy::default());
        assert_eq!(s.idle_timeout_minutes, 30);
    }

    #[test]
    fn idle_timeout_is_five_minutes_to_twelve_hours() {
        for (minutes, ok) in [(4, false), (5, true), (30, true), (720, true), (721, false)] {
            let s = SecuritySettings {
                idle_timeout_minutes: minutes,
                ..Default::default()
            };
            assert_eq!(s.validate().is_ok(), ok, "{minutes}");
        }
    }

    #[test]
    fn character_classes_are_enforced_and_named() {
        let p = PasswordPolicy {
            min_length: 10,
            require_uppercase: true,
            require_lowercase: true,
            require_digit: true,
            require_symbol: true,
        };
        assert!(p.check("Abcdefgh1!").is_ok());
        let e = p.check("abc").unwrap_err();
        assert_eq!(e.field, "password");
        assert_eq!(
            e.message,
            "must contain at least 10 characters, an uppercase letter, a digit and a symbol"
        );
        assert_eq!(
            p.check("ABCDEFGHIJ1!").unwrap_err().message,
            "must contain a lowercase letter"
        );
        // A space is not a symbol.
        assert!(p.check("Abcdefgh 1").is_err());
    }

    #[test]
    fn length_bounds() {
        let mut p = PasswordPolicy::default();
        for (len, ok) in [(7, false), (8, true), (128, true), (129, false)] {
            p.min_length = len;
            assert_eq!(p.validate().is_ok(), ok, "{len}");
        }
    }
}
