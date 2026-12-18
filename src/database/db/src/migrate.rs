// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Embedded, forward-only migrations from `src/database/migrations`.

use sqlx::{PgPool, migrate::Migrator};

use crate::Error;

/// Every migration this binary knows, embedded at build time.
pub static MIGRATOR: Migrator = sqlx::migrate!("../migrations");

/// Applies pending migrations; each runs in its own transaction.
pub async fn run(pool: &PgPool) -> Result<(), Error> {
    MIGRATOR.run(pool).await?;
    Ok(())
}

/// How the database schema compares with the migrations in this binary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SchemaStatus {
    /// Every embedded migration is applied and nothing else is.
    UpToDate { version: i64 },
    /// Some embedded migrations are not applied yet; run `papyrus migrate`.
    Pending { current: Option<i64>, latest: i64 },
    /// The database does not match this binary: an applied migration is unknown
    /// (the database is newer), was changed, or failed.
    Mismatch { reason: String },
}

impl SchemaStatus {
    pub fn is_up_to_date(&self) -> bool {
        matches!(self, Self::UpToDate { .. })
    }
}

impl std::fmt::Display for SchemaStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UpToDate { version } => write!(f, "schema is up to date (version {version})"),
            Self::Pending { current, latest } => match current {
                Some(c) => write!(
                    f,
                    "schema version {c} is behind {latest}; run `papyrus migrate`"
                ),
                None => write!(f, "database is not migrated; run `papyrus migrate`"),
            },
            Self::Mismatch { reason } => write!(f, "schema mismatch: {reason}"),
        }
    }
}

/// Compares the applied migrations with the embedded ones.
pub async fn status(pool: &PgPool) -> Result<SchemaStatus, Error> {
    let exists = sqlx::query_scalar!(
        r#"select to_regclass('public._sqlx_migrations') is not null as "exists!""#
    )
    .fetch_one(pool)
    .await?;

    let applied = if exists {
        sqlx::query!("select version, checksum, success from _sqlx_migrations order by version")
            .fetch_all(pool)
            .await?
            .into_iter()
            .map(|r| (r.version, r.checksum, r.success))
            .collect()
    } else {
        Vec::new()
    };
    Ok(compare(&MIGRATOR, &applied))
}

fn compare(migrator: &Migrator, applied: &[(i64, Vec<u8>, bool)]) -> SchemaStatus {
    let embedded: Vec<_> = migrator
        .iter()
        .filter(|m| m.migration_type.is_up_migration())
        .collect();
    let latest = embedded.iter().map(|m| m.version).max().unwrap_or(0);

    for (version, checksum, success) in applied {
        if !success {
            return SchemaStatus::Mismatch {
                reason: format!("migration {version} failed to apply"),
            };
        }
        match embedded.iter().find(|m| m.version == *version) {
            None => {
                return SchemaStatus::Mismatch {
                    reason: format!(
                        "database has migration {version}, unknown to this binary (is the binary older than the database?)"
                    ),
                };
            }
            Some(m) if m.checksum.as_ref() != checksum.as_slice() => {
                return SchemaStatus::Mismatch {
                    reason: format!("migration {version} was modified after it was applied"),
                };
            }
            Some(_) => {}
        }
    }

    let current = applied.iter().map(|(v, _, _)| *v).max();
    if embedded
        .iter()
        .all(|m| applied.iter().any(|(v, _, _)| *v == m.version))
    {
        SchemaStatus::UpToDate {
            version: current.unwrap_or(0),
        }
    } else {
        SchemaStatus::Pending { current, latest }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[sqlx::test(migrations = false)]
    async fn empty_database_is_pending(pool: PgPool) {
        let s = status(&pool).await.unwrap();
        assert!(
            matches!(s, SchemaStatus::Pending { current: None, .. }),
            "{s:?}"
        );
    }

    #[sqlx::test(migrations = false)]
    async fn migrated_database_is_up_to_date(pool: PgPool) {
        run(&pool).await.unwrap();
        let s = status(&pool).await.unwrap();
        assert!(s.is_up_to_date(), "{s:?}");
        // Running again is a no-op.
        run(&pool).await.unwrap();
        assert!(status(&pool).await.unwrap().is_up_to_date());
    }

    #[sqlx::test(migrations = false)]
    async fn unknown_applied_migration_is_a_mismatch(pool: PgPool) {
        run(&pool).await.unwrap();
        sqlx::query(
            "insert into _sqlx_migrations (version, description, success, checksum, execution_time) \
             values (9999, 'from the future', true, '\\x00', 0)",
        )
        .execute(&pool)
        .await
        .unwrap();
        let s = status(&pool).await.unwrap();
        assert!(matches!(s, SchemaStatus::Mismatch { .. }), "{s:?}");
    }

    #[sqlx::test(migrations = false)]
    async fn names_are_backfilled_from_the_email(pool: PgPool) {
        MIGRATOR.run_to(4, &pool).await.unwrap();
        sqlx::query(
            "insert into users (id, email, display_name, password_hash, role) \
             values (gen_random_uuid(), 'grace.hopper@example.com', 'Grace', 'h', 'admin')",
        )
        .execute(&pool)
        .await
        .unwrap();
        run(&pool).await.unwrap();
        let (first, last): (String, String) =
            sqlx::query_as("select first_name, last_name from users")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(first, "grace.hopper");
        assert_eq!(last, "");
        // An empty or untrimmed first name is rejected by the schema too.
        for bad in ["", " x"] {
            assert!(
                sqlx::query("update users set first_name = $1")
                    .bind(bad)
                    .execute(&pool)
                    .await
                    .is_err(),
                "{bad:?}"
            );
        }
    }

    async fn has_notes_column(pool: &PgPool) -> bool {
        sqlx::query_scalar(
            "select exists (select from information_schema.columns
             where table_name = 'passwords' and column_name = 'notes')",
        )
        .fetch_one(pool)
        .await
        .unwrap()
    }

    #[sqlx::test(migrations = false)]
    async fn plaintext_notes_are_never_dropped(pool: PgPool) {
        MIGRATOR.run_to(20, &pool).await.unwrap();
        sqlx::raw_sql(
            "insert into organizations (id, name) values ('00000000-0000-0000-0000-000000000001', 'Acme');
             insert into passwords (id, organization_id, name, notes)
             values ('00000000-0000-0000-0000-000000000002',
                     '00000000-0000-0000-0000-000000000001', 'Router', 'Rack 2')",
        )
        .execute(&pool)
        .await
        .unwrap();

        let err = run(&pool).await.unwrap_err();
        assert!(err.to_string().contains("never sealed"), "{err}");
        assert!(has_notes_column(&pool).await);
        let notes: String = sqlx::query_scalar("select notes from passwords")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(notes, "Rack 2");
        assert!(matches!(
            status(&pool).await.unwrap(),
            SchemaStatus::Pending {
                current: Some(20),
                ..
            }
        ));

        // Once `papyrus serve` has sealed and emptied them, the column goes.
        sqlx::query("update passwords set notes = ''")
            .execute(&pool)
            .await
            .unwrap();
        run(&pool).await.unwrap();
        assert!(!has_notes_column(&pool).await);
        assert!(status(&pool).await.unwrap().is_up_to_date());
    }

    #[sqlx::test(migrations = false)]
    async fn audit_log_is_append_only(pool: PgPool) {
        run(&pool).await.unwrap();
        sqlx::query(
            "insert into audit_log (id, action, resource_type) values (gen_random_uuid(), 'test', 'test')",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(
            sqlx::query("update audit_log set action = 'x'")
                .execute(&pool)
                .await
                .is_err()
        );
        assert!(
            sqlx::query("delete from audit_log")
                .execute(&pool)
                .await
                .is_err()
        );
    }
}
