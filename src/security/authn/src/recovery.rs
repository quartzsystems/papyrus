// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Single-use recovery codes for when the authenticator app is lost.
//!
//! A code is 80 random bits shown once as `XXXX-XXXX-XXXX-XXXX` in Crockford
//! base32. Only the SHA-256 of its normalized form is stored. Normalizing
//! uppercases, drops spaces and dashes, and reads `O` as `0` and `I`, `L` as
//! `1`, so a code typed from paper still matches.

use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::Error;

/// Codes issued at a time.
pub const COUNT: usize = 10;
const BYTES: usize = 10;
const CHARS: usize = BYTES * 8 / 5;
const GROUP: usize = 4;

const CROCKFORD: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// A code as shown to the user once, and the hash the database keeps.
pub type Code = (Zeroizing<String>, [u8; 32]);

/// A new code: what the user is shown, and what the database keeps.
pub fn generate() -> Result<Code, Error> {
    let mut bytes = Zeroizing::new([0u8; BYTES]);
    getrandom::fill(bytes.as_mut_slice()).map_err(|_| Error::Random)?;
    let mut plain = Zeroizing::new(String::with_capacity(CHARS));
    let mut bits: u32 = 0;
    let mut count = 0u32;
    for byte in bytes.iter() {
        bits = (bits << 8) | u32::from(*byte);
        count += 8;
        while count >= 5 {
            count -= 5;
            plain.push(char::from(CROCKFORD[((bits >> count) & 31) as usize]));
        }
        bits &= (1 << count) - 1;
    }
    let hash = hash(&plain);
    let mut display = Zeroizing::new(String::with_capacity(CHARS + CHARS / GROUP));
    for (i, c) in plain.chars().enumerate() {
        if i > 0 && i % GROUP == 0 {
            display.push('-');
        }
        display.push(c);
    }
    Ok((display, hash))
}

/// [`COUNT`] new, distinct codes.
pub fn generate_set() -> Result<Vec<Code>, Error> {
    let mut codes: Vec<Code> = Vec::with_capacity(COUNT);
    while codes.len() < COUNT {
        let code = generate()?;
        if !codes.iter().any(|(_, h)| *h == code.1) {
            codes.push(code);
        }
    }
    Ok(codes)
}

/// The canonical form of a typed code, or `None` if it cannot be one.
pub fn normalize(input: &str) -> Option<Zeroizing<String>> {
    let mut out = Zeroizing::new(String::with_capacity(CHARS));
    for c in input.chars() {
        let c = match c.to_ascii_uppercase() {
            ' ' | '-' | '\t' => continue,
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        };
        if !c.is_ascii() || !CROCKFORD.contains(&(c as u8)) {
            return None;
        }
        out.push(c);
    }
    (out.len() == CHARS).then_some(out)
}

/// SHA-256 of a normalized code, as stored.
pub fn hash(normalized: &str) -> [u8; 32] {
    Sha256::digest(normalized.as_bytes()).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_formatted_and_distinct() {
        let codes = generate_set().unwrap();
        assert_eq!(codes.len(), COUNT);
        for (display, h) in &codes {
            assert_eq!(display.len(), 19, "{}", display.as_str());
            let groups: Vec<_> = display.split('-').collect();
            assert_eq!(groups.len(), 4);
            assert!(groups.iter().all(|g| g.len() == 4));
            let normalized = normalize(display).unwrap();
            assert_eq!(hash(&normalized), *h);
        }
        let mut hashes: Vec<_> = codes.iter().map(|(_, h)| *h).collect();
        hashes.sort_unstable();
        hashes.dedup();
        assert_eq!(hashes.len(), COUNT);
    }

    #[test]
    fn normalization_forgives_typing() {
        let canonical = normalize("0123-4567-89AB-CDEF").unwrap();
        assert_eq!(canonical.as_str(), "0123456789ABCDEF");
        for typed in [
            "0123456789abcdef",
            "0123 4567 89ab cdef",
            " 0123-4567-89AB-CDEF ",
            "O123-4567-89AB-CDEF",
            "o1234567-89ab-cdef",
            "0I23-4567-89AB-CDEF",
            "0l23-4567-89AB-CDEF",
        ] {
            assert_eq!(
                normalize(typed).as_deref().map(String::as_str),
                Some(canonical.as_str()),
                "{typed:?}"
            );
        }
        for bad in [
            "",
            "0123-4567-89AB",
            "0123-4567-89AB-CDEFG",
            "0123-4567-89AB-CDEU",
        ] {
            assert!(normalize(bad).is_none(), "{bad:?}");
        }
    }
}
