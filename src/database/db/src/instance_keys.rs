// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Instance keys: data keys for secrets that belong to no organization, one per
//! purpose, stored wrapped by the master key.

use sqlx::PgPool;

use crate::Error;

/// The purpose of the key that seals users' TOTP secrets.
pub const AUTH: &str = "auth";

/// Why an instance key could not be loaded.
#[derive(Debug, thiserror::Error)]
pub enum KeyError {
    #[error(transparent)]
    Db(#[from] Error),
    /// The stored key does not unwrap: the master key is not the one this
    /// database was set up with.
    #[error(
        "the master key does not match this database: the stored {0:?} instance key cannot be \
         unwrapped with it. Use the master key file this database was created with."
    )]
    WrongMasterKey(String),
    #[error("creating an instance key failed: {0}")]
    Vault(vault::Error),
}

/// The instance key for `purpose`, created on first use. Two processes starting
/// together agree on one key: the insert does nothing if a row appeared, and the
/// stored row is what both read back.
pub async fn load_or_create(
    pool: &PgPool,
    master: &vault::MasterKey,
    purpose: &str,
) -> Result<vault::DataKey, KeyError> {
    let owner = vault::instance_key_owner(purpose);
    if let Some(wrapped) = stored(pool, purpose).await? {
        return unwrap(master, &wrapped, &owner, purpose);
    }
    let key = vault::DataKey::generate().map_err(KeyError::Vault)?;
    let wrapped = master.wrap(&key, &owner).map_err(KeyError::Vault)?;
    sqlx::query!(
        "insert into instance_keys (purpose, wrapped_key) values ($1, $2)
         on conflict (purpose) do nothing",
        purpose,
        wrapped,
    )
    .execute(pool)
    .await
    .map_err(Error::from)?;
    let wrapped = stored(pool, purpose)
        .await?
        .ok_or_else(|| Error::Corrupt(format!("instance key {purpose:?} vanished")))?;
    unwrap(master, &wrapped, &owner, purpose)
}

async fn stored(pool: &PgPool, purpose: &str) -> Result<Option<Vec<u8>>, Error> {
    Ok(sqlx::query_scalar!(
        "select wrapped_key from instance_keys where purpose = $1",
        purpose
    )
    .fetch_optional(pool)
    .await?)
}

fn unwrap(
    master: &vault::MasterKey,
    wrapped: &[u8],
    owner: &[u8],
    purpose: &str,
) -> Result<vault::DataKey, KeyError> {
    master
        .unwrap_key(wrapped, owner)
        .map_err(|_| KeyError::WrongMasterKey(purpose.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn same_key_twice_and_refused_under_another_master_key(pool: PgPool) {
        let (master, _) = vault::MasterKey::generate().unwrap();
        let first = load_or_create(&pool, &master, AUTH).await.unwrap();
        let second = load_or_create(&pool, &master, AUTH).await.unwrap();
        let sealed = first.seal(b"secret", b"row").unwrap();
        assert_eq!(second.open(&sealed, b"row").unwrap().as_slice(), b"secret");

        let (other, _) = vault::MasterKey::generate().unwrap();
        let err = load_or_create(&pool, &other, AUTH).await.unwrap_err();
        assert!(matches!(err, KeyError::WrongMasterKey(_)));
        assert!(err.to_string().contains("does not match this database"));

        // Another purpose is another key.
        let other_purpose = load_or_create(&pool, &master, "other").await.unwrap();
        assert!(other_purpose.open(&sealed, b"row").is_err());
    }
}
