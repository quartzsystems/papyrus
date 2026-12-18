// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The append-only audit log. Write entries in the same transaction as the
//! change they record.

use std::net::IpAddr;

use model::{AuditId, OffsetDateTime, OrganizationId, UserId};
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::Error;

/// One audit event to record.
#[derive(Debug, Clone)]
pub struct Entry<'a> {
    pub actor_id: Option<UserId>,
    pub organization_id: Option<OrganizationId>,
    /// Dotted verb, for example `organization.create` or `auth.login`.
    pub action: &'a str,
    /// Kind of resource acted on, for example `organization`.
    pub resource_type: &'a str,
    pub resource_id: Option<Uuid>,
    pub ip: Option<IpAddr>,
    pub detail: serde_json::Value,
}

/// A recorded audit event.
#[derive(Debug, Clone)]
pub struct Record {
    pub id: AuditId,
    pub at: OffsetDateTime,
    pub actor_id: Option<UserId>,
    pub organization_id: Option<OrganizationId>,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<Uuid>,
    pub ip: Option<String>,
    pub detail: serde_json::Value,
}

pub async fn record<'e>(ex: impl PgExecutor<'e>, e: &Entry<'_>) -> Result<AuditId, Error> {
    let id = AuditId::new();
    sqlx::query!(
        r#"insert into audit_log (id, actor_id, organization_id, action, resource_type, resource_id, ip, detail)
           values ($1, $2, $3, $4, $5, $6, $7::text::inet, $8)"#,
        id.as_uuid(),
        e.actor_id.map(|u| u.as_uuid()),
        e.organization_id.map(|o| o.as_uuid()),
        e.action,
        e.resource_type,
        e.resource_id,
        e.ip.map(|ip| ip.to_string()),
        e.detail,
    )
    .execute(ex)
    .await?;
    Ok(id)
}

/// Audit records about one resource, oldest first.
pub async fn for_resource<'e>(
    ex: impl PgExecutor<'e>,
    resource_type: &str,
    resource_id: Uuid,
) -> Result<Vec<Record>, Error> {
    let rows = sqlx::query!(
        r#"select id, at, actor_id, organization_id, action, resource_type, resource_id,
                  host(ip) as ip, detail
           from audit_log where resource_type = $1 and resource_id = $2
           order by at, id"#,
        resource_type,
        resource_id,
    )
    .fetch_all(ex)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| Record {
            id: AuditId::from_uuid(r.id),
            at: r.at,
            actor_id: r.actor_id.map(UserId::from_uuid),
            organization_id: r.organization_id.map(OrganizationId::from_uuid),
            action: r.action,
            resource_type: r.resource_type,
            resource_id: r.resource_id,
            ip: r.ip,
            detail: r.detail,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::PgPool;

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn records_and_reads_back(pool: PgPool) {
        let rid = Uuid::now_v7();
        record(
            &pool,
            &Entry {
                actor_id: None,
                organization_id: None,
                action: "auth.login_failed",
                resource_type: "user",
                resource_id: Some(rid),
                ip: Some("2001:db8::1".parse().unwrap()),
                detail: serde_json::json!({"reason": "test"}),
            },
        )
        .await
        .unwrap();
        let rows = for_resource(&pool, "user", rid).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].action, "auth.login_failed");
        assert_eq!(rows[0].ip.as_deref(), Some("2001:db8::1"));
        assert_eq!(rows[0].detail["reason"], "test");
    }
}
