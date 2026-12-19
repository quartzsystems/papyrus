// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Instance settings, one JSON document per key. A missing row means the
//! defaults.

use model::{SecuritySettings, SidebarLayout};
use sqlx::PgExecutor;

use crate::Error;

const SECURITY: &str = "security";
const ORGANIZATION_SIDEBAR: &str = "organization_sidebar";

/// The `security` settings, or the defaults if none were saved.
pub async fn security<'e>(ex: impl PgExecutor<'e>) -> Result<SecuritySettings, Error> {
    let value = sqlx::query_scalar!("select value from settings where key = $1", SECURITY)
        .fetch_optional(ex)
        .await?;
    match value {
        Some(v) => serde_json::from_value(v).map_err(|e| Error::Corrupt(e.to_string())),
        None => Ok(SecuritySettings::default()),
    }
}

/// The `security` settings, locking the row (if there is one) until the
/// transaction ends.
pub async fn security_for_update<'e>(ex: impl PgExecutor<'e>) -> Result<SecuritySettings, Error> {
    let value = sqlx::query_scalar!(
        "select value from settings where key = $1 for update",
        SECURITY
    )
    .fetch_optional(ex)
    .await?;
    match value {
        Some(v) => serde_json::from_value(v).map_err(|e| Error::Corrupt(e.to_string())),
        None => Ok(SecuritySettings::default()),
    }
}

/// Saves the `security` settings.
pub async fn set_security<'e>(
    ex: impl PgExecutor<'e>,
    settings: &SecuritySettings,
) -> Result<(), Error> {
    let value = serde_json::to_value(settings).map_err(|e| Error::Corrupt(e.to_string()))?;
    sqlx::query!(
        "insert into settings (key, value) values ($1, $2)
         on conflict (key) do update set value = excluded.value",
        SECURITY,
        value,
    )
    .execute(ex)
    .await?;
    Ok(())
}

/// The instance's default organization sidebar, or the built-in one if none
/// was saved.
pub async fn organization_sidebar<'e>(ex: impl PgExecutor<'e>) -> Result<SidebarLayout, Error> {
    let value = sqlx::query_scalar!(
        "select value from settings where key = $1",
        ORGANIZATION_SIDEBAR
    )
    .fetch_optional(ex)
    .await?;
    match value {
        Some(v) => serde_json::from_value(v).map_err(|e| Error::Corrupt(e.to_string())),
        None => Ok(SidebarLayout::default()),
    }
}

/// The default organization sidebar, locking its row (if there is one) until
/// the transaction ends.
pub async fn organization_sidebar_for_update<'e>(
    ex: impl PgExecutor<'e>,
) -> Result<SidebarLayout, Error> {
    let value = sqlx::query_scalar!(
        "select value from settings where key = $1 for update",
        ORGANIZATION_SIDEBAR
    )
    .fetch_optional(ex)
    .await?;
    match value {
        Some(v) => serde_json::from_value(v).map_err(|e| Error::Corrupt(e.to_string())),
        None => Ok(SidebarLayout::default()),
    }
}

/// Saves the default organization sidebar.
pub async fn set_organization_sidebar<'e>(
    ex: impl PgExecutor<'e>,
    layout: &SidebarLayout,
) -> Result<(), Error> {
    let value = serde_json::to_value(layout).map_err(|e| Error::Corrupt(e.to_string()))?;
    sqlx::query!(
        "insert into settings (key, value) values ($1, $2)
         on conflict (key) do update set value = excluded.value",
        ORGANIZATION_SIDEBAR,
        value,
    )
    .execute(ex)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::PgPool;

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn defaults_then_saved_values(pool: PgPool) {
        assert_eq!(security(&pool).await.unwrap(), SecuritySettings::default());
        let mut s = SecuritySettings {
            require_mfa: true,
            password_policy: model::PasswordPolicy {
                min_length: 16,
                require_symbol: true,
                ..Default::default()
            },
            idle_timeout_minutes: 45,
        };
        set_security(&pool, &s).await.unwrap();
        assert_eq!(security(&pool).await.unwrap(), s);
        s.require_mfa = false;
        set_security(&pool, &s).await.unwrap();
        assert_eq!(security_for_update(&pool).await.unwrap(), s);
    }
}
