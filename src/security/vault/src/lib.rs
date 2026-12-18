// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Envelope encryption for stored secrets.
//!
//! - The **master key** (32 random bytes, stored base64 in `master_key_file`)
//!   only wraps data keys.
//! - **Instance keys** are data keys, one per purpose, stored wrapped by the
//!   master key with `papyrus:instance-key:<purpose>` as associated data (see
//!   [`instance_key_owner`]). Secrets that belong to no organization, such as
//!   users' TOTP secrets, are sealed with one (`auth`).
//! - Each organization has its own **data key**, stored wrapped by the
//!   `organizations` instance key with the organization id as associated data
//!   (see [`DataKey::wrap`]). The server keeps instance keys in memory, never
//!   the master key.
//! - Secret values are sealed with a data key, using the owning row id as
//!   associated data, so a ciphertext copied to another row does not open.
//!
//! Sealed format: `version (1 byte) || nonce (24 bytes) || ciphertext || tag (16 bytes)`,
//! XChaCha20-Poly1305 with a random nonce per message.

use base64::{Engine, engine::general_purpose::STANDARD};
use chacha20poly1305::{
    Key, XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};
use zeroize::Zeroizing;

/// Length of every key, in bytes.
pub const KEY_LEN: usize = 32;
const NONCE_LEN: usize = 24;
const TAG_LEN: usize = 16;
const FORMAT_V1: u8 = 1;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error("the master key must be {KEY_LEN} bytes encoded as base64")]
    InvalidMasterKey,
    #[error("the operating system random number generator failed")]
    Random,
    #[error("encryption failed")]
    Seal,
    /// Wrong key, wrong associated data, or tampered ciphertext. Deliberately
    /// does not say which.
    #[error("decryption failed")]
    Open,
    #[error("unsupported sealed format")]
    Format,
}

fn random<const N: usize>() -> Result<[u8; N], Error> {
    let mut buf = [0u8; N];
    getrandom::fill(&mut buf).map_err(|_| Error::Random)?;
    Ok(buf)
}

/// Seals `plaintext` under `key`, binding it to `aad`.
fn seal(key: &[u8; KEY_LEN], plaintext: &[u8], aad: &[u8]) -> Result<Vec<u8>, Error> {
    let cipher = XChaCha20Poly1305::new(&Key::from(*key));
    let nonce = random::<NONCE_LEN>()?;
    let ciphertext = cipher
        .encrypt(
            &XNonce::from(nonce),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| Error::Seal)?;
    let mut out = Vec::with_capacity(1 + NONCE_LEN + ciphertext.len());
    out.push(FORMAT_V1);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

/// Opens a value sealed by [`seal`] with the same key and associated data.
fn open(key: &[u8; KEY_LEN], sealed: &[u8], aad: &[u8]) -> Result<Zeroizing<Vec<u8>>, Error> {
    let (&version, rest) = sealed.split_first().ok_or(Error::Format)?;
    if version != FORMAT_V1 {
        return Err(Error::Format);
    }
    if rest.len() < NONCE_LEN + TAG_LEN {
        return Err(Error::Open);
    }
    let (nonce, ciphertext) = rest.split_at(NONCE_LEN);
    let nonce: [u8; NONCE_LEN] = nonce.try_into().map_err(|_| Error::Open)?;
    let cipher = XChaCha20Poly1305::new(&Key::from(*key));
    cipher
        .decrypt(
            &XNonce::from(nonce),
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map(Zeroizing::new)
        .map_err(|_| Error::Open)
}

/// The associated data an instance key for `purpose` is wrapped with, so a
/// wrapped key stored for one purpose does not unwrap as another.
pub fn instance_key_owner(purpose: &str) -> Vec<u8> {
    format!("papyrus:instance-key:{purpose}").into_bytes()
}

/// The instance master key. Never used to seal secret values directly.
pub struct MasterKey(Zeroizing<[u8; KEY_LEN]>);

impl std::fmt::Debug for MasterKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MasterKey(..)")
    }
}

impl MasterKey {
    /// Parses the contents of a master key file: base64 of 32 bytes, with
    /// surrounding whitespace ignored.
    pub fn from_base64(encoded: &str) -> Result<Self, Error> {
        let bytes = Zeroizing::new(
            STANDARD
                .decode(encoded.trim())
                .map_err(|_| Error::InvalidMasterKey)?,
        );
        let key: [u8; KEY_LEN] = bytes
            .as_slice()
            .try_into()
            .map_err(|_| Error::InvalidMasterKey)?;
        if key.iter().all(|b| *b == 0) {
            return Err(Error::InvalidMasterKey);
        }
        Ok(Self(Zeroizing::new(key)))
    }

    /// A new random master key and its base64 encoding, for key files.
    pub fn generate() -> Result<(Self, Zeroizing<String>), Error> {
        let key = Zeroizing::new(random::<KEY_LEN>()?);
        let encoded = Zeroizing::new(STANDARD.encode(*key));
        Ok((Self(key), encoded))
    }

    /// Wraps a data key for storage, bound to its owner (the organization id).
    pub fn wrap(&self, data_key: &DataKey, owner: &[u8]) -> Result<Vec<u8>, Error> {
        seal(&self.0, data_key.0.as_slice(), owner)
    }

    /// Unwraps a stored data key for `owner`.
    pub fn unwrap_key(&self, wrapped: &[u8], owner: &[u8]) -> Result<DataKey, Error> {
        let bytes = open(&self.0, wrapped, owner)?;
        let key: [u8; KEY_LEN] = bytes.as_slice().try_into().map_err(|_| Error::Open)?;
        Ok(DataKey(Zeroizing::new(key)))
    }
}

/// A data key that seals secret values: one per organization, or an instance
/// key for secrets that belong to no organization.
pub struct DataKey(Zeroizing<[u8; KEY_LEN]>);

impl std::fmt::Debug for DataKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DataKey(..)")
    }
}

impl DataKey {
    pub fn generate() -> Result<Self, Error> {
        Ok(Self(Zeroizing::new(random::<KEY_LEN>()?)))
    }

    /// Seals a secret value, bound to the id of the row that stores it.
    pub fn seal(&self, plaintext: &[u8], row_id: &[u8]) -> Result<Vec<u8>, Error> {
        seal(&self.0, plaintext, row_id)
    }

    /// Opens a secret value sealed for `row_id`.
    pub fn open(&self, sealed: &[u8], row_id: &[u8]) -> Result<Zeroizing<Vec<u8>>, Error> {
        open(&self.0, sealed, row_id)
    }

    /// Wraps another data key for storage, bound to its owner (such as an
    /// organization id): for a key-wrapping instance key.
    pub fn wrap(&self, data_key: &DataKey, owner: &[u8]) -> Result<Vec<u8>, Error> {
        seal(&self.0, data_key.0.as_slice(), owner)
    }

    /// Unwraps a data key stored for `owner` by [`DataKey::wrap`].
    pub fn unwrap_key(&self, wrapped: &[u8], owner: &[u8]) -> Result<DataKey, Error> {
        let bytes = open(&self.0, wrapped, owner)?;
        let key: [u8; KEY_LEN] = bytes.as_slice().try_into().map_err(|_| Error::Open)?;
        Ok(DataKey(Zeroizing::new(key)))
    }

    /// Seals chunk `index` of a stream that belongs to `owner` (such as a
    /// file's id). The associated data binds the chunk to its owner, its
    /// position and whether it is the last, so chunks cannot be reordered,
    /// moved to another stream, or dropped from the end unnoticed. A stream
    /// always ends with a chunk sealed `last`, empty if need be.
    pub fn seal_chunk(
        &self,
        plaintext: &[u8],
        owner: &[u8],
        index: u64,
        last: bool,
    ) -> Result<Vec<u8>, Error> {
        seal(&self.0, plaintext, &chunk_aad(owner, index, last))
    }

    /// Opens a chunk sealed by [`DataKey::seal_chunk`] with the same owner,
    /// position and `last`.
    pub fn open_chunk(
        &self,
        sealed: &[u8],
        owner: &[u8],
        index: u64,
        last: bool,
    ) -> Result<Zeroizing<Vec<u8>>, Error> {
        open(&self.0, sealed, &chunk_aad(owner, index, last))
    }
}

/// Bytes a sealed chunk adds to its plaintext.
pub const CHUNK_OVERHEAD: usize = 1 + NONCE_LEN + TAG_LEN;

fn chunk_aad(owner: &[u8], index: u64, last: bool) -> Vec<u8> {
    let mut aad = b"papyrus:chunk:".to_vec();
    aad.extend_from_slice(owner);
    aad.extend_from_slice(&index.to_be_bytes());
    aad.push(u8::from(last));
    aad
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seal_open_round_trip() {
        let dk = DataKey::generate().unwrap();
        let sealed = dk.seal(b"hunter2", b"row-1").unwrap();
        assert_eq!(sealed[0], FORMAT_V1);
        assert_eq!(sealed.len(), 1 + NONCE_LEN + 7 + TAG_LEN);
        assert_eq!(dk.open(&sealed, b"row-1").unwrap().as_slice(), b"hunter2");
    }

    #[test]
    fn data_keys_wrap_data_keys_for_one_owner() {
        let outer = DataKey::generate().unwrap();
        let inner = DataKey::generate().unwrap();
        let wrapped = outer.wrap(&inner, b"org-1").unwrap();
        let back = outer.unwrap_key(&wrapped, b"org-1").unwrap();
        let sealed = inner.seal(b"secret", b"row").unwrap();
        assert_eq!(back.open(&sealed, b"row").unwrap().as_slice(), b"secret");
        assert!(outer.unwrap_key(&wrapped, b"org-2").is_err());
        assert!(
            DataKey::generate()
                .unwrap()
                .unwrap_key(&wrapped, b"org-1")
                .is_err()
        );
    }

    #[test]
    fn chunks_open_only_in_place() {
        let dk = DataKey::generate().unwrap();
        let sealed = dk.seal_chunk(b"part", b"file-1", 3, false).unwrap();
        assert_eq!(sealed.len(), 4 + CHUNK_OVERHEAD);
        assert_eq!(
            dk.open_chunk(&sealed, b"file-1", 3, false)
                .unwrap()
                .as_slice(),
            b"part"
        );
        assert!(dk.open_chunk(&sealed, b"file-1", 2, false).is_err());
        assert!(dk.open_chunk(&sealed, b"file-1", 3, true).is_err());
        assert!(dk.open_chunk(&sealed, b"file-2", 3, false).is_err());
        assert!(dk.open(&sealed, b"file-1").is_err());
    }

    #[test]
    fn nonces_differ_per_message() {
        let dk = DataKey::generate().unwrap();
        assert_ne!(dk.seal(b"x", b"r").unwrap(), dk.seal(b"x", b"r").unwrap());
    }

    #[test]
    fn wrong_row_id_does_not_open() {
        let dk = DataKey::generate().unwrap();
        let sealed = dk.seal(b"secret", b"row-1").unwrap();
        assert_eq!(dk.open(&sealed, b"row-2").unwrap_err(), Error::Open);
    }

    #[test]
    fn wrong_key_does_not_open() {
        let sealed = DataKey::generate().unwrap().seal(b"secret", b"r").unwrap();
        let other = DataKey::generate().unwrap();
        assert_eq!(other.open(&sealed, b"r").unwrap_err(), Error::Open);
    }

    #[test]
    fn tampering_is_detected() {
        let dk = DataKey::generate().unwrap();
        let mut sealed = dk.seal(b"secret", b"r").unwrap();
        let last = sealed.len() - 1;
        sealed[last] ^= 1;
        assert_eq!(dk.open(&sealed, b"r").unwrap_err(), Error::Open);
        assert_eq!(dk.open(&[], b"r").unwrap_err(), Error::Format);
        assert_eq!(dk.open(&[9, 1, 2], b"r").unwrap_err(), Error::Format);
        assert_eq!(dk.open(&[FORMAT_V1, 1, 2], b"r").unwrap_err(), Error::Open);
    }

    #[test]
    fn envelope_wraps_data_keys_per_owner() {
        let (mk, encoded) = MasterKey::generate().unwrap();
        let reloaded = MasterKey::from_base64(&format!("{}\n", encoded.as_str())).unwrap();

        let dk = DataKey::generate().unwrap();
        let sealed_value = dk.seal(b"password", b"row").unwrap();
        let wrapped = mk.wrap(&dk, b"org-1").unwrap();

        let unwrapped = reloaded.unwrap_key(&wrapped, b"org-1").unwrap();
        assert_eq!(
            unwrapped.open(&sealed_value, b"row").unwrap().as_slice(),
            b"password"
        );
        assert_eq!(
            reloaded.unwrap_key(&wrapped, b"org-2").unwrap_err(),
            Error::Open
        );
    }

    #[test]
    fn instance_keys_are_bound_to_purpose_and_master_key() {
        let (mk, _) = MasterKey::generate().unwrap();
        let (other, _) = MasterKey::generate().unwrap();
        let dk = DataKey::generate().unwrap();
        let sealed = dk.seal(b"totp secret", b"user-1").unwrap();
        let wrapped = mk.wrap(&dk, &instance_key_owner("auth")).unwrap();

        let back = mk
            .unwrap_key(&wrapped, &instance_key_owner("auth"))
            .unwrap();
        assert_eq!(
            back.open(&sealed, b"user-1").unwrap().as_slice(),
            b"totp secret"
        );
        assert_eq!(
            mk.unwrap_key(&wrapped, &instance_key_owner("other"))
                .unwrap_err(),
            Error::Open
        );
        assert_eq!(
            other
                .unwrap_key(&wrapped, &instance_key_owner("auth"))
                .unwrap_err(),
            Error::Open
        );
        // An organization id that happens to read like the purpose is no match.
        assert_eq!(mk.unwrap_key(&wrapped, b"auth").unwrap_err(), Error::Open);
    }

    #[test]
    fn master_key_parsing_is_strict() {
        assert!(MasterKey::from_base64("").is_err());
        assert!(MasterKey::from_base64("not base64!").is_err());
        assert!(MasterKey::from_base64(&STANDARD.encode([1u8; 16])).is_err());
        assert!(MasterKey::from_base64(&STANDARD.encode([0u8; 32])).is_err());
        assert!(MasterKey::from_base64(&STANDARD.encode([7u8; 32])).is_ok());
    }

    #[test]
    fn keys_do_not_leak_through_debug() {
        let (mk, encoded) = MasterKey::generate().unwrap();
        assert!(!format!("{mk:?}").contains(encoded.as_str()));
    }
}
