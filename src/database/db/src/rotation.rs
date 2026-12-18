// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Key rotation, for `papyrus keys`. Each function works in the caller's
//! transaction: it rewrites what the old key protected under a new one, then
//! reads back everything it wrote and opens it with the new key, so a commit
//! only follows a rotation that is known to be whole. Nothing here commits.

use sqlx::PgConnection;
use uuid::Uuid;

use model::OrganizationId;

use crate::{
    Error, attachments, instance_keys,
    passwords::{self, ORGANIZATIONS_KEY},
};

fn corrupt(what: impl std::fmt::Display) -> Error {
    Error::Corrupt(what.to_string())
}

/// Rewraps every instance key, now wrapped by `old`, with `new`. Returns how
/// many there are.
pub async fn rewrap_instance_keys(
    tx: &mut PgConnection,
    old: &vault::MasterKey,
    new: &vault::MasterKey,
) -> Result<u64, Error> {
    let rows =
        sqlx::query!("select purpose, wrapped_key from instance_keys order by purpose for update")
            .fetch_all(&mut *tx)
            .await?;
    let mut probes = Vec::with_capacity(rows.len());
    for r in &rows {
        let owner = vault::instance_key_owner(&r.purpose);
        let key = old.unwrap_key(&r.wrapped_key, &owner).map_err(|_| {
            corrupt(format_args!(
                "the {:?} instance key does not unwrap with the current master key",
                r.purpose
            ))
        })?;
        let wrapped = new.wrap(&key, &owner).map_err(corrupt)?;
        sqlx::query!(
            "update instance_keys set wrapped_key = $2 where purpose = $1",
            r.purpose,
            wrapped
        )
        .execute(&mut *tx)
        .await?;
        probes.push((
            r.purpose.clone(),
            key.seal(b"probe", b"rotation").map_err(corrupt)?,
        ));
    }
    // What was written unwraps with the new key to the same key.
    for (purpose, probe) in probes {
        let wrapped = sqlx::query_scalar!(
            "select wrapped_key from instance_keys where purpose = $1",
            purpose
        )
        .fetch_one(&mut *tx)
        .await?;
        let key = new
            .unwrap_key(&wrapped, &vault::instance_key_owner(&purpose))
            .map_err(|_| {
                corrupt(format_args!(
                    "the rewrapped {purpose:?} key does not unwrap"
                ))
            })?;
        key.open(&probe, b"rotation")
            .map_err(|_| corrupt(format_args!("the rewrapped {purpose:?} key is another key")))?;
    }
    Ok(rows.len() as u64)
}

/// The instance key for `purpose`, locked, with the master key it is wrapped by.
async fn locked_instance_key(
    tx: &mut PgConnection,
    master: &vault::MasterKey,
    purpose: &str,
) -> Result<vault::DataKey, Error> {
    let wrapped = sqlx::query_scalar!(
        "select wrapped_key from instance_keys where purpose = $1 for update",
        purpose
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| corrupt(format_args!("there is no {purpose:?} instance key yet")))?;
    master
        .unwrap_key(&wrapped, &vault::instance_key_owner(purpose))
        .map_err(|_| {
            corrupt(format_args!(
                "the {purpose:?} instance key does not unwrap with the master key"
            ))
        })
}

/// Replaces the instance key for `purpose` (`auth` or `organizations`) with a
/// new one: `auth` reseals every user's TOTP secret, `organizations` rewraps
/// every organization's data key. Returns how many were rewritten.
pub async fn rotate_instance_key(
    tx: &mut PgConnection,
    master: &vault::MasterKey,
    purpose: &str,
) -> Result<u64, Error> {
    if purpose != instance_keys::AUTH && purpose != ORGANIZATIONS_KEY {
        return Err(Error::Invalid("the purpose is auth or organizations"));
    }
    let old = locked_instance_key(&mut *tx, master, purpose).await?;
    let new = vault::DataKey::generate().map_err(corrupt)?;
    let count = if purpose == instance_keys::AUTH {
        reseal_totp_secrets(&mut *tx, &old, &new).await?
    } else {
        rewrap_organization_keys(&mut *tx, &old, &new).await?
    };
    let wrapped = master
        .wrap(&new, &vault::instance_key_owner(purpose))
        .map_err(corrupt)?;
    sqlx::query!(
        "update instance_keys set wrapped_key = $2 where purpose = $1",
        purpose,
        wrapped
    )
    .execute(&mut *tx)
    .await?;
    let reread = locked_instance_key(&mut *tx, master, purpose).await?;
    let probe = new.seal(b"probe", b"rotation").map_err(corrupt)?;
    reread
        .open(&probe, b"rotation")
        .map_err(|_| corrupt(format_args!("the new {purpose:?} key did not store")))?;
    Ok(count)
}

/// TOTP secrets are sealed with the user id as associated data.
async fn reseal_totp_secrets(
    tx: &mut PgConnection,
    old: &vault::DataKey,
    new: &vault::DataKey,
) -> Result<u64, Error> {
    let rows =
        sqlx::query!("select user_id, secret_sealed from user_totp order by user_id for update")
            .fetch_all(&mut *tx)
            .await?;
    for r in &rows {
        let plain = old
            .open(&r.secret_sealed, r.user_id.as_bytes())
            .map_err(|_| {
                corrupt(format_args!(
                    "the TOTP secret of user {} does not open",
                    r.user_id
                ))
            })?;
        let sealed = new.seal(&plain, r.user_id.as_bytes()).map_err(corrupt)?;
        sqlx::query!(
            "update user_totp set secret_sealed = $2 where user_id = $1",
            r.user_id,
            sealed
        )
        .execute(&mut *tx)
        .await?;
    }
    let written = sqlx::query!("select user_id, secret_sealed from user_totp")
        .fetch_all(&mut *tx)
        .await?;
    for r in &written {
        new.open(&r.secret_sealed, r.user_id.as_bytes())
            .map_err(|_| {
                corrupt(format_args!(
                    "the resealed TOTP secret of user {} does not open",
                    r.user_id
                ))
            })?;
    }
    Ok(rows.len() as u64)
}

/// Organization data keys are wrapped with the organization id as associated
/// data.
async fn rewrap_organization_keys(
    tx: &mut PgConnection,
    old: &vault::DataKey,
    new: &vault::DataKey,
) -> Result<u64, Error> {
    let rows = sqlx::query!(
        "select organization_id, wrapped_key from organization_keys
         order by organization_id for update"
    )
    .fetch_all(&mut *tx)
    .await?;
    let mut probes = Vec::with_capacity(rows.len());
    for r in &rows {
        let owner = r.organization_id.as_bytes();
        let key = old.unwrap_key(&r.wrapped_key, owner).map_err(|_| {
            corrupt(format_args!(
                "the data key of organization {} does not unwrap",
                r.organization_id
            ))
        })?;
        let wrapped = new.wrap(&key, owner).map_err(corrupt)?;
        sqlx::query!(
            "update organization_keys set wrapped_key = $2 where organization_id = $1",
            r.organization_id,
            wrapped
        )
        .execute(&mut *tx)
        .await?;
        probes.push((
            r.organization_id,
            key.seal(b"probe", b"rotation").map_err(corrupt)?,
        ));
    }
    for (organization, probe) in probes {
        let wrapped = sqlx::query_scalar!(
            "select wrapped_key from organization_keys where organization_id = $1",
            organization
        )
        .fetch_one(&mut *tx)
        .await?;
        new.unwrap_key(&wrapped, organization.as_bytes())
            .and_then(|k| k.open(&probe, b"rotation").map(drop))
            .map_err(|_| {
                corrupt(format_args!(
                    "the rewrapped data key of organization {organization} does not open"
                ))
            })?;
    }
    Ok(rows.len() as u64)
}

/// Builds the associated data of one sealed column for a password id.
type Aad = fn(Uuid) -> Vec<u8>;

/// The sealed columns of a password, with the associated data of each.
const COLUMNS: [(&str, Aad); 3] = [
    ("value", passwords::password_aad),
    ("TOTP secret", passwords::otp_aad),
    ("notes", passwords::notes_aad),
];

/// Gives `organization` a new data key and reseals its passwords' values, TOTP
/// secrets and notes with it, those their revisions keep too, and rewraps its
/// attachments' keys. Returns how many values were resealed; an
/// organization with no data key yet has nothing to rotate.
pub async fn rotate_organization_key(
    tx: &mut PgConnection,
    wrapping: &vault::DataKey,
    organization: OrganizationId,
) -> Result<u64, Error> {
    let owner = organization.as_uuid();
    let Some(wrapped) = sqlx::query_scalar!(
        "select wrapped_key from organization_keys where organization_id = $1 for update",
        owner
    )
    .fetch_optional(&mut *tx)
    .await?
    else {
        return Ok(0);
    };
    let old = wrapping
        .unwrap_key(&wrapped, owner.as_bytes())
        .map_err(|_| {
            corrupt(format_args!(
                "the data key of organization {organization} does not unwrap"
            ))
        })?;
    let new = vault::DataKey::generate().map_err(corrupt)?;

    let rows = sqlx::query!(
        "select id, password_sealed, otp_sealed, notes_sealed from passwords
         where organization_id = $1 order by id for update",
        owner
    )
    .fetch_all(&mut *tx)
    .await?;
    let mut count = 0;
    for r in &rows {
        let mut resealed: [Option<Vec<u8>>; 3] = [None, None, None];
        for (i, sealed) in [&r.password_sealed, &r.otp_sealed, &r.notes_sealed]
            .into_iter()
            .enumerate()
        {
            let Some(sealed) = sealed else { continue };
            let (what, aad) = COLUMNS[i];
            let plain = old.open(sealed, &aad(r.id)).map_err(|_| {
                corrupt(format_args!(
                    "the {what} of password {} does not open",
                    r.id
                ))
            })?;
            resealed[i] = Some(new.seal(&plain, &aad(r.id)).map_err(corrupt)?);
            count += 1;
        }
        let [password, otp, notes] = resealed;
        sqlx::query!(
            "update passwords set password_sealed = $2, otp_sealed = $3, notes_sealed = $4
             where id = $1",
            r.id,
            password,
            otp,
            notes
        )
        .execute(&mut *tx)
        .await?;
    }
    count += reseal_revisions(&mut *tx, &old, &new, organization).await?;
    count += rewrap_attachment_keys(&mut *tx, &old, &new, organization).await?;
    let wrapped = wrapping.wrap(&new, owner.as_bytes()).map_err(corrupt)?;
    sqlx::query!(
        "update organization_keys set wrapped_key = $2 where organization_id = $1",
        owner,
        wrapped
    )
    .execute(&mut *tx)
    .await?;

    // Read back: the stored key unwraps, and opens every value written.
    let key = passwords::organization_key(&mut *tx, wrapping, organization).await?;
    let written = sqlx::query!(
        "select id, password_sealed, otp_sealed, notes_sealed from passwords
         where organization_id = $1",
        owner
    )
    .fetch_all(&mut *tx)
    .await?;
    for r in &written {
        for (i, sealed) in [&r.password_sealed, &r.otp_sealed, &r.notes_sealed]
            .into_iter()
            .enumerate()
        {
            let Some(sealed) = sealed else { continue };
            let (what, aad) = COLUMNS[i];
            key.open(sealed, &aad(r.id)).map_err(|_| {
                corrupt(format_args!(
                    "the resealed {what} of password {} does not open",
                    r.id
                ))
            })?;
        }
    }
    let revisions = sqlx::query!(
        "select r.id, r.password_id, r.password_sealed, r.otp_sealed, r.notes_sealed
         from password_revisions r join passwords p on p.id = r.password_id
         where p.organization_id = $1",
        owner
    )
    .fetch_all(&mut *tx)
    .await?;
    for r in &revisions {
        for (i, sealed) in [&r.password_sealed, &r.otp_sealed, &r.notes_sealed]
            .into_iter()
            .enumerate()
        {
            let Some(sealed) = sealed else { continue };
            let (what, aad) = COLUMNS[i];
            key.open(sealed, &aad(r.password_id)).map_err(|_| {
                corrupt(format_args!(
                    "the resealed {what} of password revision {} does not open",
                    r.id
                ))
            })?;
        }
    }
    let files = sqlx::query!(
        "select id, wrapped_key from attachments where organization_id = $1",
        owner
    )
    .fetch_all(&mut *tx)
    .await?;
    for r in &files {
        key.unwrap_key(&r.wrapped_key, &attachments::key_aad(r.id))
            .map_err(|_| {
                corrupt(format_args!(
                    "the rewrapped key of attachment {} does not unwrap",
                    r.id
                ))
            })?;
    }
    Ok(count)
}

/// Reseals the value, TOTP secret and notes every revision of
/// `organization`'s passwords keeps, sealed for the password's id.
async fn reseal_revisions(
    tx: &mut PgConnection,
    old: &vault::DataKey,
    new: &vault::DataKey,
    organization: OrganizationId,
) -> Result<u64, Error> {
    let rows = sqlx::query!(
        "select r.id, r.password_id, r.password_sealed, r.otp_sealed, r.notes_sealed
         from password_revisions r join passwords p on p.id = r.password_id
         where p.organization_id = $1 order by r.id for update of r",
        organization.as_uuid()
    )
    .fetch_all(&mut *tx)
    .await?;
    let mut count = 0;
    for r in &rows {
        let mut resealed: [Option<Vec<u8>>; 3] = [None, None, None];
        for (i, sealed) in [&r.password_sealed, &r.otp_sealed, &r.notes_sealed]
            .into_iter()
            .enumerate()
        {
            let Some(sealed) = sealed else { continue };
            let (what, aad) = COLUMNS[i];
            let plain = old.open(sealed, &aad(r.password_id)).map_err(|_| {
                corrupt(format_args!(
                    "the {what} of password revision {} does not open",
                    r.id
                ))
            })?;
            resealed[i] = Some(new.seal(&plain, &aad(r.password_id)).map_err(corrupt)?);
            count += 1;
        }
        let [password, otp, notes] = resealed;
        sqlx::query!(
            "update password_revisions
             set password_sealed = $2, otp_sealed = $3, notes_sealed = $4
             where id = $1",
            r.id,
            password,
            otp,
            notes
        )
        .execute(&mut *tx)
        .await?;
    }
    Ok(count)
}

/// Rewraps the keys of `organization`'s attachments. The files on disk are
/// sealed with those keys, which do not change, so the files stay as they are.
async fn rewrap_attachment_keys(
    tx: &mut PgConnection,
    old: &vault::DataKey,
    new: &vault::DataKey,
    organization: OrganizationId,
) -> Result<u64, Error> {
    let rows = sqlx::query!(
        "select id, wrapped_key from attachments where organization_id = $1
         order by id for update",
        organization.as_uuid()
    )
    .fetch_all(&mut *tx)
    .await?;
    for r in &rows {
        let aad = attachments::key_aad(r.id);
        let key = old.unwrap_key(&r.wrapped_key, &aad).map_err(|_| {
            corrupt(format_args!(
                "the key of attachment {} does not unwrap",
                r.id
            ))
        })?;
        let wrapped = new.wrap(&key, &aad).map_err(corrupt)?;
        sqlx::query!(
            "update attachments set wrapped_key = $2 where id = $1",
            r.id,
            wrapped
        )
        .execute(&mut *tx)
        .await?;
    }
    Ok(rows.len() as u64)
}
