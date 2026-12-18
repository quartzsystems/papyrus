// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Destructive maintenance for uninstalling: dropping or emptying the
//! configured database. Used by `papyrus db drop` and `papyrus db wipe`.
//!
//! The database name always comes from the configured connection options. It
//! is validated as a plain identifier and quoted before it appears in SQL;
//! `postgres`, `template0` and `template1` are never touched.

use std::{fmt, net::IpAddr, time::Duration};

use sqlx::{
    AssertSqlSafe, Connection, PgConnection,
    postgres::{PgConnectOptions, PgDatabaseError},
};

/// The maintenance database `drop` connects to.
const MAINTENANCE_DATABASE: &str = "postgres";

/// Databases this module refuses to drop or empty.
const PROTECTED: [&str; 3] = ["postgres", "template0", "template1"];

/// PostgreSQL's identifier limit (NAMEDATALEN - 1).
const MAX_IDENTIFIER_BYTES: usize = 63;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Why a maintenance command did not do its job.
#[derive(Debug, thiserror::Error)]
pub enum MaintenanceError {
    /// The configured database name is unusable or protected. Nothing was tried.
    #[error("refused: {0}")]
    Refused(String),
    /// The server is reachable but the configured role may not do this.
    #[error("permission denied: {0}")]
    PermissionDenied(String),
    /// The server could not be reached or would not accept the connection.
    #[error("unreachable: {0}")]
    Unreachable(String),
    /// Anything else.
    #[error("{0}")]
    Failed(String),
}

/// Where the configured database lives, without credentials.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub database: String,
    /// Host name, address or Unix socket directory.
    pub host: String,
    pub port: u16,
    pub username: String,
    /// The server is on this machine: `localhost`, a loopback address or a
    /// Unix socket.
    pub local: bool,
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "database \"{}\" on {}:{} (as role \"{}\")",
            self.database, self.host, self.port, self.username
        )
    }
}

/// Describes and validates the configured database.
pub fn target(options: &PgConnectOptions) -> Result<Target, MaintenanceError> {
    let database = options
        .get_database()
        .ok_or_else(|| MaintenanceError::Refused("database_url names no database".into()))?;
    validate_name(database)?;
    let (host, local) = match options.get_socket() {
        Some(socket) => (socket.display().to_string(), true),
        None => {
            let host = options.get_host();
            (host.to_owned(), is_local_host(host))
        }
    };
    Ok(Target {
        database: database.to_owned(),
        host,
        port: options.get_port(),
        username: options.get_username().to_owned(),
        local,
    })
}

/// When `database_url` reaches a server on another machine without checking
/// its certificate and host name (`sslmode` other than `verify-full`; the
/// default is `prefer`), the line to log at startup; `None` otherwise, or if
/// the URL does not parse (connecting reports that).
pub fn tls_warning(database_url: &str) -> Option<String> {
    let options: PgConnectOptions = database_url.parse().ok()?;
    if options.get_socket().is_some() || is_local_host(options.get_host()) {
        return None;
    }
    let mode = database_url
        .split_once('?')
        .map(|(_, query)| query)
        .unwrap_or_default()
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .filter(|(k, _)| k.eq_ignore_ascii_case("sslmode") || k.eq_ignore_ascii_case("ssl-mode"))
        .map(|(_, v)| v.to_ascii_lowercase())
        .next_back()
        .unwrap_or_else(|| "prefer".to_owned());
    if mode == "verify-full" {
        return None;
    }
    Some(format!(
        "the database server {host} is reached with sslmode={mode}, which does not verify its \
         certificate and name: anyone on the network path can read or change the traffic, \
         passwords included. Add sslmode=verify-full to database_url (and \
         sslrootcert=/path/to/ca.pem if the server's certificate is from a private CA)",
        host = options.get_host()
    ))
}

fn is_local_host(host: &str) -> bool {
    // A host starting with '/' is a Unix socket directory.
    if host.eq_ignore_ascii_case("localhost") || host.starts_with('/') {
        return true;
    }
    host.trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<IpAddr>()
        .is_ok_and(|ip| ip.is_loopback())
}

/// Accepts plain identifiers only (`[A-Za-z_][A-Za-z0-9_]*`, at most 63 bytes)
/// and refuses the protected databases.
pub fn validate_name(name: &str) -> Result<(), MaintenanceError> {
    let mut chars = name.chars();
    let plain = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && name.len() <= MAX_IDENTIFIER_BYTES;
    if !plain {
        return Err(MaintenanceError::Refused(format!(
            "database name {name:?} is not a plain identifier ([A-Za-z_][A-Za-z0-9_]*, at most 63 bytes)"
        )));
    }
    if PROTECTED.iter().any(|p| p.eq_ignore_ascii_case(name)) {
        return Err(MaintenanceError::Refused(format!(
            "refusing to touch the {name} database"
        )));
    }
    Ok(())
}

/// Quotes an identifier for SQL (doubling any `"`).
fn quote_ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// What `drop_database` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dropped {
    Dropped,
    /// There was no such database; nothing to do.
    DidNotExist,
}

/// Connects to the `postgres` maintenance database on the same server with the
/// configured credentials and runs `DROP DATABASE "<name>" WITH (FORCE)`.
///
/// Succeeds when the configured role owns the database. A role that does not
/// gets `PermissionDenied`, and so does one that may reach its own database but
/// not the maintenance database. `Unreachable` means the server could not be
/// reached at all.
pub async fn drop_database(options: &PgConnectOptions) -> Result<Dropped, MaintenanceError> {
    let target = target(options)?;
    let maintenance = options.clone().database(MAINTENANCE_DATABASE);
    let mut conn = match connect(&maintenance).await {
        Ok(conn) => conn,
        Err(e) => {
            // Reachable, but not the maintenance database? Then the role cannot
            // drop from here; let the caller try another way.
            return match connect(options).await {
                Ok(other) => {
                    let _ = other.close().await;
                    Err(MaintenanceError::PermissionDenied(format!(
                        "cannot connect to the \"{MAINTENANCE_DATABASE}\" maintenance database: {e}"
                    )))
                }
                Err(_) => Err(classify(e)),
            };
        }
    };

    let exists = sqlx::query_scalar!(
        r#"select exists (select 1 from pg_database where datname = $1) as "exists!""#,
        target.database,
    )
    .fetch_one(&mut conn)
    .await
    .map_err(classify)?;
    if !exists {
        let _ = conn.close().await;
        return Ok(Dropped::DidNotExist);
    }

    // The name is a validated plain identifier, and quoted.
    let statement = format!(
        "drop database {} with (force)",
        quote_ident(&target.database)
    );
    let result = sqlx::raw_sql(AssertSqlSafe(statement))
        .execute(&mut conn)
        .await
        .map_err(classify);
    let _ = conn.close().await;
    result.map(|_| Dropped::Dropped)
}

/// Drops every object in the configured database's `public` schema that is not
/// part of an extension: the tables, views, sequences, functions and types the
/// migrations created, and the `_sqlx_migrations` bookkeeping table. Runs in
/// one transaction, so it either empties the schema or changes nothing.
/// Returns the number of objects dropped.
pub async fn wipe(options: &PgConnectOptions) -> Result<u64, MaintenanceError> {
    target(options)?;
    let mut conn = connect(options).await.map_err(classify)?;
    let result = wipe_on(&mut conn).await;
    let _ = conn.close().await;
    result
}

async fn wipe_on(conn: &mut PgConnection) -> Result<u64, MaintenanceError> {
    let mut tx = conn.begin().await.map_err(classify)?;
    let statements = sqlx::query_scalar!(
        r#"
        with objects as (
            -- Tables first: dropping them takes their indexes, triggers,
            -- sequences they own and row types with them.
            select 1 as ord, format('drop table if exists %I.%I cascade', n.nspname, c.relname) as stmt
            from pg_class c join pg_namespace n on n.oid = c.relnamespace
            where n.nspname = 'public' and c.relkind in ('r', 'p', 'f')
              and not exists (select 1 from pg_depend d
                              where d.classid = 'pg_class'::regclass and d.objid = c.oid and d.deptype = 'e')
            union all
            select 2, format('drop %s if exists %I.%I cascade',
                             case c.relkind when 'v' then 'view'
                                            when 'm' then 'materialized view'
                                            else 'sequence' end,
                             n.nspname, c.relname)
            from pg_class c join pg_namespace n on n.oid = c.relnamespace
            where n.nspname = 'public' and c.relkind in ('v', 'm', 'S')
              and not exists (select 1 from pg_depend d
                              where d.classid = 'pg_class'::regclass and d.objid = c.oid and d.deptype = 'e')
            union all
            select 3, format('drop routine if exists %I.%I(%s) cascade',
                             n.nspname, p.proname, pg_get_function_identity_arguments(p.oid))
            from pg_proc p join pg_namespace n on n.oid = p.pronamespace
            where n.nspname = 'public'
              and not exists (select 1 from pg_depend d
                              where d.classid = 'pg_proc'::regclass and d.objid = p.oid and d.deptype = 'e')
            union all
            -- Free-standing types: enums, domains, ranges and composite types
            -- made with CREATE TYPE (not the row types of tables).
            select 4, format('drop %s if exists %I.%I cascade',
                             case t.typtype when 'd' then 'domain' else 'type' end,
                             n.nspname, t.typname)
            from pg_type t join pg_namespace n on n.oid = t.typnamespace
            left join pg_class c on c.oid = t.typrelid
            where n.nspname = 'public'
              and (t.typtype in ('e', 'd', 'r') or (t.typtype = 'c' and c.relkind = 'c'))
              and not exists (select 1 from pg_depend d
                              where d.classid = 'pg_type'::regclass and d.objid = t.oid and d.deptype = 'e')
        )
        select stmt as "stmt!" from objects order by ord, stmt
        "#
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(classify)?;

    let count = statements.len() as u64;
    for statement in statements {
        // Built by PostgreSQL's format() with %I-quoted names.
        sqlx::raw_sql(AssertSqlSafe(statement))
            .execute(&mut *tx)
            .await
            .map_err(classify)?;
    }
    tx.commit().await.map_err(classify)?;
    Ok(count)
}

async fn connect(options: &PgConnectOptions) -> Result<PgConnection, sqlx::Error> {
    match tokio::time::timeout(CONNECT_TIMEOUT, PgConnection::connect_with(options)).await {
        Ok(result) => result,
        Err(_) => Err(sqlx::Error::PoolTimedOut),
    }
}

/// insufficient_privilege
const SQLSTATE_INSUFFICIENT_PRIVILEGE: &str = "42501";

fn classify(e: sqlx::Error) -> MaintenanceError {
    match &e {
        sqlx::Error::Database(db) => {
            let code = db.code().unwrap_or_default();
            let message = db
                .try_downcast_ref::<PgDatabaseError>()
                .map_or_else(|| db.message().to_owned(), |pg| pg.message().to_owned());
            if code == SQLSTATE_INSUFFICIENT_PRIVILEGE {
                MaintenanceError::PermissionDenied(message)
            } else if code.starts_with("28") || code.starts_with("08") || code == "3D000" {
                // Authentication, connection, or the database is missing.
                MaintenanceError::Unreachable(message)
            } else {
                MaintenanceError::Failed(format!("{message} (SQLSTATE {code})"))
            }
        }
        sqlx::Error::Io(_)
        | sqlx::Error::Tls(_)
        | sqlx::Error::Protocol(_)
        | sqlx::Error::PoolTimedOut
        | sqlx::Error::Configuration(_) => MaintenanceError::Unreachable(e.to_string()),
        _ => MaintenanceError::Failed(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(url: &str) -> PgConnectOptions {
        url.parse().unwrap()
    }

    #[test]
    fn plain_identifiers_only() {
        for good in ["papyrus", "Papyrus_2", "_x", &"a".repeat(63)] {
            assert!(validate_name(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "1abc",
            "pa-pyrus",
            "pa pyrus",
            "x\"; drop database y; --",
            "päpyrus",
            &"a".repeat(64),
        ] {
            assert!(
                matches!(validate_name(bad), Err(MaintenanceError::Refused(_))),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn protected_databases_are_refused() {
        for name in ["postgres", "template0", "template1", "POSTGRES"] {
            assert!(
                matches!(validate_name(name), Err(MaintenanceError::Refused(_))),
                "{name}"
            );
        }
    }

    #[test]
    fn quoting_doubles_quotes() {
        assert_eq!(quote_ident("papyrus"), "\"papyrus\"");
        assert_eq!(quote_ident("a\"b"), "\"a\"\"b\"");
    }

    #[test]
    fn target_reports_host_without_password() {
        let t = target(&opts(
            "postgres://papyrus:s3cret@db.example.com:6543/papyrus",
        ))
        .unwrap();
        assert_eq!(t.database, "papyrus");
        assert_eq!(t.host, "db.example.com");
        assert_eq!(t.port, 6543);
        assert_eq!(t.username, "papyrus");
        assert!(!t.local);
        assert!(!t.to_string().contains("s3cret"));
    }

    #[test]
    fn local_hosts_are_recognized() {
        for url in [
            "postgres://u@localhost/papyrus",
            "postgres://u@127.0.0.1/papyrus",
            "postgres://u@127.0.0.2:5432/papyrus",
            "postgres://u@[::1]/papyrus",
            "postgres://u@db.example.com/papyrus?host=/var/run/postgresql",
        ] {
            assert!(target(&opts(url)).unwrap().local, "{url}");
        }
        assert!(
            !target(&opts("postgres://u@10.0.0.5/papyrus"))
                .unwrap()
                .local
        );
    }

    #[test]
    fn a_url_without_a_protected_or_any_database_is_refused() {
        assert!(matches!(
            target(&opts("postgres://u@localhost/postgres")),
            Err(MaintenanceError::Refused(_))
        ));
    }

    #[test]
    fn tls_is_asked_of_remote_servers_only() {
        for (url, warns) in [
            ("postgres://u@localhost/papyrus", false),
            ("postgres://u@127.0.0.1:5432/papyrus?sslmode=disable", false),
            ("postgres://u@[::1]/papyrus", false),
            ("postgres:///papyrus?host=/run/postgresql", false),
            ("postgres://u@db.example.com/papyrus", true),
            ("postgres://u@db.example.com/papyrus?sslmode=require", true),
            (
                "postgres://u@db.example.com/papyrus?sslmode=verify-ca",
                true,
            ),
            (
                "postgres://u@db.example.com/papyrus?sslmode=verify-full",
                false,
            ),
            (
                "postgres://u@10.0.0.5/papyrus?sslmode=verify-full&sslrootcert=/etc/ca.pem",
                false,
            ),
        ] {
            assert_eq!(tls_warning(url).is_some(), warns, "{url}");
        }
        let line = tls_warning("postgres://u@db.example.com/papyrus?sslmode=require").unwrap();
        assert!(
            line.contains("db.example.com") && line.contains("sslmode=require"),
            "{line}"
        );
        assert!(
            line.contains("sslmode=verify-full") && line.contains("sslrootcert"),
            "{line}"
        );
    }
}
