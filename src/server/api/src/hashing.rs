// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Password hashing for handlers. Each argon2id run takes 19 MiB and a core
//! for a while, so they share a semaphore sized to the machine's parallelism:
//! a request waits at most [`WAIT`] for a turn and is then told to come back
//! (`503 busy`, `Retry-After: 1`) instead of queueing without bound. Every
//! `hash_password`, `verify_password` and `dummy_verify` in this crate goes
//! through here.

use std::{sync::Arc, time::Duration};

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::{
    AppState,
    error::{ApiError, ApiResult},
};

/// The longest a request waits for a free hashing slot.
pub const WAIT: Duration = Duration::from_secs(2);

/// One slot per core the process may use.
pub fn semaphore() -> Arc<Semaphore> {
    let permits = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    Arc::new(Semaphore::new(permits))
}

async fn permit(state: &AppState) -> ApiResult<OwnedSemaphorePermit> {
    match tokio::time::timeout(WAIT, state.hashing.clone().acquire_owned()).await {
        Ok(Ok(permit)) => Ok(permit),
        Ok(Err(e)) => Err(ApiError::internal(e)),
        Err(_) => Err(ApiError::busy()),
    }
}

/// Runs `f` on the blocking pool once a slot is free.
async fn run<T: Send + 'static>(
    state: &AppState,
    f: impl FnOnce() -> T + Send + 'static,
) -> ApiResult<T> {
    let permit = permit(state).await?;
    tokio::task::spawn_blocking(move || {
        let out = f();
        drop(permit);
        out
    })
    .await
    .map_err(ApiError::internal)
}

/// Checks `password` against a stored PHC string.
pub async fn verify(state: &AppState, password: String, phc: String) -> ApiResult<bool> {
    run(state, move || authn::verify_password(&password, &phc)).await
}

/// Spends as long as [`verify`] for an account that does not exist.
pub async fn dummy_verify(state: &AppState, password: String) -> ApiResult<()> {
    run(state, move || authn::dummy_verify(&password)).await
}

/// Hashes a new password.
pub async fn hash(state: &AppState, password: String) -> ApiResult<String> {
    run(state, move || authn::hash_password(&password))
        .await?
        .map_err(ApiError::internal)
}
