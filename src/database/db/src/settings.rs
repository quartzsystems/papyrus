// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Instance settings, one JSON document per key. A missing row means the
//! defaults.

use model::{
    Avatar, BrandingSettings, EmailSettings, ImageFormat, OffsetDateTime, SecuritySettings,
    SidebarLayout,
};
use serde::{Serialize, de::DeserializeOwned};
use sqlx::PgExecutor;

use crate::Error;

const SECURITY: &str = "security";
const ORGANIZATION_SIDEBAR: &str = "organization_sidebar";
const BRANDING: &str = "branding";
const EMAIL: &str = "email";

/// The settings under `key`, or the defaults if none were saved.
async fn get<'e, T: DeserializeOwned + Default>(
    ex: impl PgExecutor<'e>,
    key: &str,
) -> Result<T, Error> {
    let value = sqlx::query_scalar!("select value from settings where key = $1", key)
        .fetch_optional(ex)
        .await?;
    match value {
        Some(v) => serde_json::from_value(v).map_err(|e| Error::Corrupt(e.to_string())),
        None => Ok(T::default()),
    }
}

/// The settings under `key`, locking the row (if there is one) until the
/// transaction ends.
async fn get_for_update<'e, T: DeserializeOwned + Default>(
    ex: impl PgExecutor<'e>,
    key: &str,
) -> Result<T, Error> {
    let value = sqlx::query_scalar!("select value from settings where key = $1 for update", key)
        .fetch_optional(ex)
        .await?;
    match value {
        Some(v) => serde_json::from_value(v).map_err(|e| Error::Corrupt(e.to_string())),
        None => Ok(T::default()),
    }
}

/// Saves the settings under `key`.
async fn set<'e, T: Serialize>(
    ex: impl PgExecutor<'e>,
    key: &str,
    settings: &T,
) -> Result<(), Error> {
    let value = serde_json::to_value(settings).map_err(|e| Error::Corrupt(e.to_string()))?;
    sqlx::query!(
        "insert into settings (key, value) values ($1, $2)
         on conflict (key) do update set value = excluded.value",
        key,
        value,
    )
    .execute(ex)
    .await?;
    Ok(())
}

/// The instance's look and address.
pub async fn branding<'e>(ex: impl PgExecutor<'e>) -> Result<BrandingSettings, Error> {
    get(ex, BRANDING).await
}

pub async fn branding_for_update<'e>(ex: impl PgExecutor<'e>) -> Result<BrandingSettings, Error> {
    get_for_update(ex, BRANDING).await
}

pub async fn set_branding<'e>(
    ex: impl PgExecutor<'e>,
    settings: &BrandingSettings,
) -> Result<(), Error> {
    set(ex, BRANDING, settings).await
}

/// How the instance sends e-mail.
pub async fn email<'e>(ex: impl PgExecutor<'e>) -> Result<EmailSettings, Error> {
    get(ex, EMAIL).await
}

pub async fn email_for_update<'e>(ex: impl PgExecutor<'e>) -> Result<EmailSettings, Error> {
    get_for_update(ex, EMAIL).await
}

pub async fn set_email<'e>(ex: impl PgExecutor<'e>, settings: &EmailSettings) -> Result<(), Error> {
    set(ex, EMAIL, settings).await
}

/// The instance's own logo.
#[derive(Debug, Clone)]
pub struct StoredLogo {
    pub format: ImageFormat,
    pub data: Vec<u8>,
    pub updated_at: OffsetDateTime,
}

/// The instance's own logo, or `None` for Papyrus's.
pub async fn logo<'e>(ex: impl PgExecutor<'e>) -> Result<Option<StoredLogo>, Error> {
    let row = sqlx::query!("select content_type, data, updated_at from instance_logo")
        .fetch_optional(ex)
        .await?;
    row.map(|r| {
        Ok(StoredLogo {
            format: ImageFormat::from_content_type(&r.content_type)
                .ok_or_else(|| Error::Corrupt(format!("logo type {}", r.content_type)))?,
            data: r.data,
            updated_at: r.updated_at,
        })
    })
    .transpose()
}

/// When the instance's logo was last set, if it has one.
pub async fn logo_updated_at<'e>(ex: impl PgExecutor<'e>) -> Result<Option<OffsetDateTime>, Error> {
    Ok(sqlx::query_scalar!("select updated_at from instance_logo")
        .fetch_optional(ex)
        .await?)
}

/// Sets or replaces the instance's logo and returns when it was set.
pub async fn set_logo<'e>(
    ex: impl PgExecutor<'e>,
    image: &Avatar,
) -> Result<OffsetDateTime, Error> {
    Ok(sqlx::query_scalar!(
        r#"insert into instance_logo (content_type, data)
           values ($1, $2)
           on conflict (singleton) do update
               set content_type = excluded.content_type,
                   data = excluded.data,
                   updated_at = greatest(now(), instance_logo.updated_at + interval '1 millisecond')
           returning updated_at"#,
        image.format().content_type(),
        image.data(),
    )
    .fetch_one(ex)
    .await?)
}

/// Goes back to the Papyrus logo. Returns whether there was another.
pub async fn remove_logo<'e>(ex: impl PgExecutor<'e>) -> Result<bool, Error> {
    let done = sqlx::query!("delete from instance_logo")
        .execute(ex)
        .await?;
    Ok(done.rows_affected() > 0)
}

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
