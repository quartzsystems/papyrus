// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Time-based one-time passwords (RFC 6238 over RFC 4226 HOTP).
//!
//! HMAC-SHA-1, six digits and a 30-second step: the one combination every
//! authenticator app supports. Nothing here reads the clock; callers pass the
//! Unix time, so tests control it. Secrets are zeroed when dropped and never
//! appear in `Debug` output.
//!
//! The same arithmetic serves sign-in (one secret per user, sealed at rest) and
//! any other TOTP secret Papyrus stores, such as one kept with a password.

use hmac::{Hmac, KeyInit, Mac};
use sha1::Sha1;
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

use crate::Error;

/// Digits in a code.
pub const DIGITS: u32 = 6;
/// Length of a step, in seconds.
pub const PERIOD: u64 = 30;
/// Length of a generated secret, in bytes (160 bits, as RFC 4226 recommends).
pub const SECRET_LEN: usize = 20;
/// Steps accepted either side of the current one, for clock drift.
pub const WINDOW: u64 = 1;

const BASE32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// A TOTP shared secret.
pub struct Secret(Zeroizing<Vec<u8>>);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(..)")
    }
}

impl Secret {
    /// A new random secret from the operating system's generator.
    pub fn generate() -> Result<Self, Error> {
        let mut bytes = Zeroizing::new(vec![0u8; SECRET_LEN]);
        getrandom::fill(&mut bytes).map_err(|_| Error::Random)?;
        Ok(Self(bytes))
    }

    /// A secret from its raw bytes, such as an opened sealed value.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self(Zeroizing::new(bytes.to_vec()))
    }

    /// Parses a base32 secret as authenticator apps and other services show
    /// it: case, spaces, dashes and `=` padding are ignored. `None` if it is
    /// not base32 or empty.
    pub fn from_base32(encoded: &str) -> Option<Self> {
        let mut bits: u64 = 0;
        let mut count = 0u32;
        let mut out = Zeroizing::new(Vec::with_capacity(encoded.len() * 5 / 8));
        for c in encoded.bytes() {
            if matches!(c, b' ' | b'-' | b'=') {
                continue;
            }
            let c = c.to_ascii_uppercase();
            let value = BASE32.iter().position(|b| *b == c)?;
            bits = (bits << 5) | value as u64;
            count += 5;
            if count >= 8 {
                count -= 8;
                out.push((bits >> count) as u8);
                bits &= (1 << count) - 1;
            }
        }
        if out.is_empty() {
            return None;
        }
        Some(Self(out))
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// The secret as unpadded base32, as authenticator apps take it.
    pub fn to_base32(&self) -> Zeroizing<String> {
        let mut out = Zeroizing::new(String::with_capacity(self.0.len().div_ceil(5) * 8));
        let mut bits: u64 = 0;
        let mut count = 0u32;
        for byte in self.0.iter() {
            bits = (bits << 8) | u64::from(*byte);
            count += 8;
            while count >= 5 {
                count -= 5;
                out.push(char::from(BASE32[((bits >> count) & 31) as usize]));
            }
            bits &= (1 << count) - 1;
        }
        if count > 0 {
            out.push(char::from(BASE32[((bits << (5 - count)) & 31) as usize]));
        }
        out
    }
}

/// The step that contains `now_unix`.
pub fn step_at(now_unix: u64) -> u64 {
    now_unix / PERIOD
}

/// RFC 4226 HOTP value for `counter`, with `digits` digits.
fn hotp(secret: &Secret, counter: u64, digits: u32) -> u32 {
    // HMAC takes a key of any length; this cannot fail.
    let Ok(mut mac) = Hmac::<Sha1>::new_from_slice(secret.as_bytes()) else {
        return 0;
    };
    mac.update(&counter.to_be_bytes());
    let digest = mac.finalize().into_bytes();
    let offset = usize::from(digest[digest.len() - 1] & 0x0f);
    let binary = u32::from_be_bytes([
        digest[offset] & 0x7f,
        digest[offset + 1],
        digest[offset + 2],
        digest[offset + 3],
    ]);
    binary % 10u32.pow(digits)
}

fn format_code(value: u32) -> Zeroizing<String> {
    Zeroizing::new(format!("{value:0width$}", width = DIGITS as usize))
}

/// The code for the step that contains `now_unix`.
pub fn generate(secret: &Secret, now_unix: u64) -> Zeroizing<String> {
    format_code(hotp(secret, step_at(now_unix), DIGITS))
}

/// Seconds until the code for `now_unix` changes.
pub fn seconds_remaining(now_unix: u64) -> u64 {
    PERIOD - now_unix % PERIOD
}

/// Exactly six ASCII digits after trimming and removing inner spaces.
fn normalize(code: &str) -> Option<Zeroizing<String>> {
    let digits: Zeroizing<String> =
        Zeroizing::new(code.trim().chars().filter(|c| !c.is_whitespace()).collect());
    (digits.len() == DIGITS as usize && digits.bytes().all(|b| b.is_ascii_digit()))
        .then_some(digits)
}

/// Checks `code` against the current step and one step either side. Returns
/// the matched step, or `None` if the code is wrong, malformed, or for a step
/// at or below `last_used_step` (a replay). The comparison is constant time.
pub fn verify(
    secret: &Secret,
    code: &str,
    now_unix: u64,
    last_used_step: Option<u64>,
) -> Option<u64> {
    let code = normalize(code)?;
    let current = step_at(now_unix);
    let mut matched = None;
    // Every candidate is computed and compared, whichever matches.
    for step in current.saturating_sub(WINDOW)..=current.saturating_add(WINDOW) {
        let expected = format_code(hotp(secret, step, DIGITS));
        let fresh = last_used_step.is_none_or(|last| step > last);
        if bool::from(expected.as_bytes().ct_eq(code.as_bytes())) && fresh {
            matched = Some(step);
        }
    }
    matched
}

/// Percent-encodes everything but RFC 3986 unreserved characters.
fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The `otpauth://` URI authenticator apps read from a QR code, for example
/// `otpauth://totp/Papyrus:ada%40example.com?secret=…&issuer=Papyrus&…`.
pub fn otpauth_uri(secret: &Secret, issuer: &str, account: &str) -> Zeroizing<String> {
    let issuer = percent_encode(issuer);
    Zeroizing::new(format!(
        "otpauth://totp/{issuer}:{account}?secret={secret}&issuer={issuer}&algorithm=SHA1&digits={DIGITS}&period={PERIOD}",
        account = percent_encode(account),
        secret = secret.to_base32().as_str(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rfc_secret() -> Secret {
        Secret::from_bytes(b"12345678901234567890")
    }

    #[test]
    fn rfc6238_sha1_vectors() {
        let s = rfc_secret();
        // RFC 6238 Appendix B, SHA-1, eight digits.
        let cases = [
            (59u64, 94_287_082u32),
            (1_111_111_109, 7_081_804),
            (1_111_111_111, 14_050_471),
            (1_234_567_890, 89_005_924),
            (2_000_000_000, 69_279_037),
            (20_000_000_000, 65_353_130),
        ];
        for (time, expected) in cases {
            assert_eq!(hotp(&s, step_at(time), 8), expected, "T = {time}");
            // Six digits are the last six of the same value.
            assert_eq!(
                generate(&s, time).as_str(),
                format!("{:06}", expected % 1_000_000),
                "T = {time}"
            );
        }
    }

    #[test]
    fn rfc4226_hotp_vectors() {
        let s = rfc_secret();
        let expected = [
            755_224, 287_082, 359_152, 969_429, 338_314, 254_676, 287_922, 162_583, 399_871,
            520_489,
        ];
        for (counter, value) in expected.into_iter().enumerate() {
            assert_eq!(hotp(&s, counter as u64, 6), value);
        }
    }

    #[test]
    fn accepts_one_step_either_side() {
        let s = Secret::generate().unwrap();
        let now = 1_700_000_000;
        let step = step_at(now);
        for offset in [-30i64, 0, 30] {
            let code = generate(&s, now.saturating_add_signed(offset));
            assert_eq!(
                verify(&s, &code, now, None),
                Some(step.saturating_add_signed(offset / 30)),
                "offset {offset}"
            );
        }
        let old = generate(&s, now - 60);
        assert_eq!(verify(&s, &old, now, None), None);
        let early = generate(&s, now + 60);
        assert_eq!(verify(&s, &early, now, None), None);
    }

    #[test]
    fn rejects_replays() {
        let s = Secret::generate().unwrap();
        let now = 1_700_000_000;
        let code = generate(&s, now);
        let step = verify(&s, &code, now, None).unwrap();
        assert_eq!(verify(&s, &code, now, Some(step)), None);
        assert_eq!(verify(&s, &code, now, Some(step + 1)), None);
        assert_eq!(verify(&s, &code, now, Some(step - 1)), Some(step));
        // The next step's code is still good after this one was used.
        let next = generate(&s, now + 30);
        assert_eq!(verify(&s, &next, now + 30, Some(step)), Some(step + 1));
    }

    #[test]
    fn rejects_malformed_codes() {
        let s = Secret::generate().unwrap();
        let now = 1_700_000_000;
        let code = generate(&s, now);
        let spaced = format!(" {} {} ", &code[..3], &code[3..]);
        assert!(verify(&s, &spaced, now, None).is_some());
        for bad in [
            "",
            "12345",
            "1234567",
            "12a456",
            "١٢٣٤٥٦",
            &format!("{}0", code.as_str()),
            &code[1..],
        ] {
            assert_eq!(verify(&s, bad, now, None), None, "{bad:?}");
        }
    }

    #[test]
    fn base32_round_trips() {
        let s = rfc_secret();
        assert_eq!(s.to_base32().as_str(), "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        let parsed = Secret::from_base32("gezd gnbv-gy3t qojq gezd gnbv gy3t qojq====").unwrap();
        assert_eq!(parsed.as_bytes(), s.as_bytes());
        assert_eq!(Secret::from_bytes(b"f").to_base32().as_str(), "MY");
        assert_eq!(
            Secret::from_bytes(b"foobar").to_base32().as_str(),
            "MZXW6YTBOI"
        );
        assert!(Secret::from_base32("not base32!").is_none());
        assert!(Secret::from_base32("").is_none());
        let g = Secret::generate().unwrap();
        assert_eq!(g.as_bytes().len(), SECRET_LEN);
        assert_eq!(g.to_base32().len(), 32);
        assert_eq!(
            Secret::from_base32(&g.to_base32()).unwrap().as_bytes(),
            g.as_bytes()
        );
    }

    #[test]
    fn otpauth_uri_is_well_formed() {
        let s = rfc_secret();
        let uri = otpauth_uri(&s, "Papyrus", "ada+ops@example.com");
        assert_eq!(
            uri.as_str(),
            "otpauth://totp/Papyrus:ada%2Bops%40example.com\
             ?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=Papyrus\
             &algorithm=SHA1&digits=6&period=30"
        );
        assert!(otpauth_uri(&s, "My Co", "a").starts_with("otpauth://totp/My%20Co:a?"));
    }

    #[test]
    fn secrets_do_not_leak_through_debug() {
        let s = rfc_secret();
        let shown = format!("{s:?}");
        assert!(!shown.contains("1234"));
        assert!(!shown.contains(s.to_base32().as_str()));
    }

    #[test]
    fn remaining_seconds() {
        assert_eq!(seconds_remaining(0), 30);
        assert_eq!(seconds_remaining(29), 1);
        assert_eq!(seconds_remaining(30), 30);
    }
}
