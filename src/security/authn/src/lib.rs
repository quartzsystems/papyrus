// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Password hashing, session tokens, CSRF tokens, TOTP and recovery codes.
//!
//! - Passwords are hashed with argon2id (default parameters) into PHC strings.
//!   Only absolute bounds are checked here; the instance's password policy
//!   (length and character classes) is `model::PasswordPolicy`.
//! - Session tokens are 32 random bytes, base64url in the cookie; only their
//!   SHA-256 is stored, so the sessions table holds nothing a client could replay.
//! - CSRF tokens are 32 random bytes, base64url, compared in constant time.
//! - [`totp`]: RFC 6238 one-time codes for the second sign-in factor.
//! - [`recovery`]: single-use recovery codes, stored as SHA-256.

pub mod recovery;
pub mod totp;

use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

/// The shortest password any policy may allow, in characters. The instance's
/// own rule (`model::PasswordPolicy`) is usually stricter.
pub const MIN_PASSWORD_LEN: usize = 8;
/// Maximum password length, in bytes, to bound hashing cost.
pub const MAX_PASSWORD_BYTES: usize = 1024;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("password must be at least {MIN_PASSWORD_LEN} characters")]
    PasswordTooShort,
    #[error("password must be at most {MAX_PASSWORD_BYTES} bytes")]
    PasswordTooLong,
    #[error("password hashing failed: {0}")]
    Hash(String),
    #[error("the operating system random number generator failed")]
    Random,
}

/// Checks the absolute bounds every new password must meet, whatever the
/// instance's policy says.
pub fn check_password_policy(password: &str) -> Result<(), Error> {
    if password.chars().count() < MIN_PASSWORD_LEN {
        return Err(Error::PasswordTooShort);
    }
    if password.len() > MAX_PASSWORD_BYTES {
        return Err(Error::PasswordTooLong);
    }
    Ok(())
}

/// Hashes a password with argon2id and a random salt; returns a PHC string.
pub fn hash_password(password: &str) -> Result<String, Error> {
    check_password_policy(password)?;
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| Error::Hash(e.to_string()))
}

/// Verifies a password against a stored PHC string. Any error (including a
/// malformed hash) is a failed verification.
pub fn verify_password(password: &str, phc: &str) -> bool {
    if password.len() > MAX_PASSWORD_BYTES {
        return false;
    }
    Argon2::default()
        .verify_password(password.as_bytes(), phc)
        .is_ok()
}

/// Spends the same time as a real verification, for unknown accounts, so login
/// timing does not reveal whether an e-mail address is registered.
pub fn dummy_verify(password: &str) {
    static DUMMY: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    let dummy = DUMMY.get_or_init(|| {
        let throwaway = URL_SAFE_NO_PAD.encode(random_bytes::<24>().ok()?);
        hash_password(&throwaway).ok()
    });
    if let Some(phc) = dummy {
        let _ = verify_password(password, phc);
    }
}

fn random_bytes<const N: usize>() -> Result<[u8; N], Error> {
    let mut buf = [0u8; N];
    getrandom::fill(&mut buf).map_err(|_| Error::Random)?;
    Ok(buf)
}

/// A freshly issued session token. `secret` goes into the cookie and is never
/// stored; `hash` is what the database keeps.
#[derive(Clone)]
pub struct SessionToken {
    pub secret: String,
    pub hash: [u8; 32],
}

impl std::fmt::Debug for SessionToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionToken").finish_non_exhaustive()
    }
}

impl SessionToken {
    pub fn generate() -> Result<Self, Error> {
        let secret = URL_SAFE_NO_PAD.encode(random_bytes::<32>()?);
        let hash = hash_session_token(&secret);
        Ok(Self { secret, hash })
    }
}

/// SHA-256 of a session token as presented in a cookie.
pub fn hash_session_token(secret: &str) -> [u8; 32] {
    Sha256::digest(secret.as_bytes()).into()
}

/// A new random CSRF token.
pub fn generate_csrf_token() -> Result<String, Error> {
    Ok(URL_SAFE_NO_PAD.encode(random_bytes::<32>()?))
}

/// Constant-time comparison of a presented CSRF token with the expected one.
pub fn csrf_matches(presented: &str, expected: &str) -> bool {
    !expected.is_empty() && presented.as_bytes().ct_eq(expected.as_bytes()).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_are_argon2id_and_verify() {
        let h = hash_password("correct horse battery").unwrap();
        assert!(h.starts_with("$argon2id$"));
        assert!(verify_password("correct horse battery", &h));
        assert!(!verify_password("wrong horse battery", &h));
    }

    #[test]
    fn same_password_hashes_differently() {
        let a = hash_password("correct horse battery").unwrap();
        let b = hash_password("correct horse battery").unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn policy_is_enforced() {
        assert!(matches!(
            hash_password("short"),
            Err(Error::PasswordTooShort)
        ));
        assert!(matches!(
            check_password_policy(&"x".repeat(MAX_PASSWORD_BYTES + 1)),
            Err(Error::PasswordTooLong)
        ));
    }

    #[test]
    fn malformed_hash_never_verifies() {
        assert!(!verify_password("anything at all", "not-a-hash"));
        assert!(!verify_password("anything at all", ""));
        dummy_verify("anything at all");
    }

    #[test]
    fn session_tokens_are_random_and_hashed() {
        let a = SessionToken::generate().unwrap();
        let b = SessionToken::generate().unwrap();
        assert_ne!(a.secret, b.secret);
        assert_eq!(a.secret.len(), 43);
        assert_eq!(hash_session_token(&a.secret), a.hash);
        assert_ne!(a.hash, b.hash);
        assert!(!format!("{a:?}").contains(&a.secret));
    }

    #[test]
    fn csrf_tokens_compare_exactly() {
        let t = generate_csrf_token().unwrap();
        assert!(csrf_matches(&t, &t));
        assert!(!csrf_matches("", &t));
        assert!(!csrf_matches(&t[..10], &t));
        assert!(!csrf_matches("", ""));
    }
}
