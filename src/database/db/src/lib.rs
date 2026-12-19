// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! PostgreSQL pool, repositories and the migration runner.
//!
//! SQL is written by hand in `sqlx::query!` macros, checked at compile time
//! against the `.sqlx/` offline cache. Repository functions take a connection
//! (`&mut PgConnection`) so callers can group a change and its audit row in one
//! transaction.

pub mod attachments;
pub mod audit;
pub mod avatars;
pub mod document_statuses;
pub mod documents;
mod error;
pub mod groups;
pub mod home;
pub mod instance_keys;
pub mod items;
pub mod maintenance;
pub mod mfa;
pub mod migrate;
pub mod organizations;
pub mod password_categories;
pub mod password_resets;
pub mod password_revisions;
pub mod passwords;
pub mod related_items;
pub mod roles;
pub mod rotation;
pub mod sessions;
pub mod settings;
pub mod users;

use std::time::Duration;

pub use error::Error;
pub use migrate::{MIGRATOR, SchemaStatus};
pub use sqlx::{
    PgConnection, PgExecutor, PgPool, Postgres, Transaction, postgres::PgConnectOptions,
};

/// Opens a connection pool. Does not migrate.
pub async fn connect(database_url: &str) -> Result<PgPool, Error> {
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(16)
        .acquire_timeout(Duration::from_secs(5))
        .connect(database_url)
        .await?;
    Ok(pool)
}

/// Round-trips a trivial query, for readiness checks.
pub async fn ping(pool: &PgPool) -> Result<(), Error> {
    sqlx::query!("select 1 as one").fetch_one(pool).await?;
    Ok(())
}
