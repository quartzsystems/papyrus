// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! `papyrus keys ...`: replacing the master key, an instance key or an
//! organization's data key. Each command refuses to run while
//! papyrus.service is active (exit 5, as `papyrus db`), runs in one
//! transaction that it checks by reopening what it wrote before committing,
//! and writes an audit row with `"via": "cli"` and counts, never key material.

use std::{
    io::Write,
    path::{Path, PathBuf},
    process::ExitCode,
};

use anyhow::{Context, Result, bail};
use clap::{Subcommand, ValueEnum};
use model::OrganizationId;

use crate::{
    config::Config,
    db_cmd::{EXIT_FAILED, EXIT_SERVICE_RUNNING, service_running},
    keys::load_master_key,
};

#[derive(Debug, Subcommand)]
pub enum KeysCommand {
    /// Create a new master key file and rewrap every instance key with it.
    /// Then point master_key_file at the new file and back it up; the old file
    /// is left in place
    #[command(name = "rotate-master")]
    Master {
        /// Where to write the new key (created with mode 0600; an existing
        /// file is never overwritten)
        #[arg(long, value_name = "PATH")]
        new_key_file: PathBuf,
    },
    /// Replace an instance key: auth reseals every user's authenticator
    /// secret, organizations rewraps every organization's data key
    #[command(name = "rotate-instance")]
    Instance {
        #[arg(long, value_enum)]
        purpose: Purpose,
    },
    /// Give one organization a new data key and reseal its stored passwords'
    /// values, one-time-code secrets and notes with it
    #[command(name = "rotate-organization")]
    Organization {
        /// The organization's id or short id
        #[arg(long, value_name = "ID")]
        organization: String,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Purpose {
    Auth,
    Organizations,
}

impl Purpose {
    fn as_str(self) -> &'static str {
        match self {
            Self::Auth => db::instance_keys::AUTH,
            Self::Organizations => db::passwords::ORGANIZATIONS_KEY,
        }
    }
}

pub async fn run(config: &Config, command: KeysCommand) -> ExitCode {
    if service_running() {
        eprintln!(
            "papyrus keys: papyrus.service is running; stop it first (systemctl stop papyrus)"
        );
        return ExitCode::from(EXIT_SERVICE_RUNNING);
    }
    match execute(config, command).await {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("papyrus keys: {e:#}");
            ExitCode::from(EXIT_FAILED)
        }
    }
}

async fn execute(config: &Config, command: KeysCommand) -> Result<String> {
    let pool = db::connect(config.database_url()?).await?;
    let master = load_master_key(&config.master_key_file)?;
    match command {
        KeysCommand::Master { new_key_file } => {
            let n = rotate_master(&pool, &master, &new_key_file).await?;
            Ok(format!(
                "rewrapped {n} instance keys with the new master key in {new}.\n\
                 Two steps are left:\n  \
                 1. set master_key_file = \"{new}\" in the configuration (or \
                 PAPYRUS_MASTER_KEY_FILE), then start papyrus;\n  \
                 2. back up {new}: without it the database cannot be read.\n\
                 The old key file {old} no longer opens anything; delete it once the new one is backed up.",
                new = new_key_file.display(),
                old = config.master_key_file.display(),
            ))
        }
        KeysCommand::Instance { purpose } => {
            let n = rotate_instance(&pool, &master, purpose).await?;
            Ok(match purpose {
                Purpose::Auth => format!("new auth key: resealed {n} authenticator secrets"),
                Purpose::Organizations => {
                    format!("new organizations key: rewrapped {n} organization data keys")
                }
            })
        }
        KeysCommand::Organization { organization } => {
            let organizations_key =
                db::instance_keys::load_or_create(&pool, &master, db::passwords::ORGANIZATIONS_KEY)
                    .await?;
            let org = resolve(&pool, &organization).await?;
            let n = rotate_organization(&pool, &organizations_key, org).await?;
            Ok(format!(
                "new data key for organization {org}: resealed {n} values"
            ))
        }
    }
}

async fn resolve(pool: &db::PgPool, given: &str) -> Result<OrganizationId> {
    let id = match given.trim().parse::<i64>() {
        Ok(short) => db::organizations::id_for_short_id(pool, short).await,
        Err(_) => {
            let id: OrganizationId = given.trim().parse().map_err(|_| {
                anyhow::anyhow!("{given:?} is neither an organization id nor a short id")
            })?;
            db::organizations::get(pool, id).await.map(|o| o.id)
        }
    };
    match id {
        Ok(id) => Ok(id),
        Err(db::Error::NotFound) => bail!("there is no organization {given:?}"),
        Err(e) => Err(e.into()),
    }
}

fn entry(
    action: &str,
    organization: Option<OrganizationId>,
    detail: serde_json::Value,
) -> db::audit::Entry<'_> {
    db::audit::Entry {
        actor_id: None,
        organization_id: organization,
        action,
        resource_type: "key",
        resource_id: organization.map(|o| o.as_uuid()),
        ip: None,
        detail,
    }
}

/// Writes the new key first: a failure after that leaves an unused file, never
/// a database wrapped with a key nobody has.
pub async fn rotate_master(
    pool: &db::PgPool,
    master: &vault::MasterKey,
    new_key_file: &Path,
) -> Result<u64> {
    let (new, encoded) = vault::MasterKey::generate()?;
    write_new_key(new_key_file, &encoded)?;
    let mut tx = pool.begin().await?;
    let n = db::rotation::rewrap_instance_keys(&mut tx, master, &new)
        .await
        .with_context(|| {
            format!(
                "nothing was changed; delete the unused {}",
                new_key_file.display()
            )
        })?;
    db::audit::record(
        &mut *tx,
        &entry(
            "keys.rotate_master",
            None,
            serde_json::json!({ "via": "cli", "instance_keys": n }),
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(n)
}

fn write_new_key(path: &Path, encoded: &str) -> Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).with_context(|| {
        format!(
            "creating {} (an existing file is never overwritten)",
            path.display()
        )
    })?;
    file.write_all(encoded.as_bytes())?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    Ok(())
}

pub async fn rotate_instance(
    pool: &db::PgPool,
    master: &vault::MasterKey,
    purpose: Purpose,
) -> Result<u64> {
    let mut tx = pool.begin().await?;
    let n = db::rotation::rotate_instance_key(&mut tx, master, purpose.as_str()).await?;
    let counted = match purpose {
        Purpose::Auth => "totp_secrets",
        Purpose::Organizations => "organization_keys",
    };
    db::audit::record(
        &mut *tx,
        &entry(
            "keys.rotate_instance",
            None,
            serde_json::json!({ "via": "cli", "purpose": purpose.as_str(), counted: n }),
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(n)
}

pub async fn rotate_organization(
    pool: &db::PgPool,
    organizations_key: &vault::DataKey,
    organization: OrganizationId,
) -> Result<u64> {
    let mut tx = pool.begin().await?;
    let n = db::rotation::rotate_organization_key(&mut tx, organizations_key, organization).await?;
    db::audit::record(
        &mut *tx,
        &entry(
            "keys.rotate_organization",
            Some(organization),
            serde_json::json!({ "via": "cli", "values": n }),
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use axum::{
        Router,
        body::Body,
        http::{Method, Request, StatusCode, header},
    };
    use http_body_util::BodyExt;
    use serde_json::{Value, json};
    use sqlx::PgPool;
    use tower::ServiceExt;

    use super::*;

    const PW: &str = "correct horse battery staple";
    const SECRET: &[u8] = b"12345678901234567890";
    const OTP: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";
    const VALUE: &str = "x7#Lq9!vR2@m";

    fn now() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }

    async fn app(pool: &PgPool, master: &vault::MasterKey) -> Router {
        let auth = db::instance_keys::load_or_create(pool, master, db::instance_keys::AUTH)
            .await
            .unwrap();
        let orgs =
            db::instance_keys::load_or_create(pool, master, db::passwords::ORGANIZATIONS_KEY)
                .await
                .unwrap();
        api::app(api::AppState::new(pool.clone(), auth, orgs))
    }

    async fn call(
        app: &Router,
        method: Method,
        uri: &str,
        cookie: Option<&str>,
        csrf: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, axum::http::HeaderMap, Value) {
        let mut req = Request::builder().method(method).uri(uri);
        if let Some(c) = cookie {
            req = req.header(header::COOKIE, c);
        }
        if let Some(t) = csrf {
            req = req.header("x-csrf-token", t);
        }
        let req = match body {
            Some(b) => req
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(b.to_string())),
            None => req.body(Body::empty()),
        }
        .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        let body = body.collect().await.unwrap().to_bytes();
        (
            parts.status,
            parts.headers,
            serde_json::from_slice(&body).unwrap_or(Value::Null),
        )
    }

    fn cookie(headers: &axum::http::HeaderMap) -> String {
        headers
            .get(header::SET_COOKIE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(';').next())
            .unwrap()
            .to_owned()
    }

    /// Ada, an administrator with an authenticator: signing in opens her TOTP
    /// secret with the auth key. Returns her session cookie and CSRF token.
    async fn sign_in(pool: &PgPool, app: &Router) -> (String, String) {
        // A new sign-in in the same 30 seconds is not a replay for this test.
        sqlx::query("update user_totp set last_used_step = null")
            .execute(pool)
            .await
            .unwrap();
        let (status, headers, _) = call(
            app,
            Method::POST,
            "/api/v1/auth/login",
            None,
            None,
            Some(json!({ "email": "ada@example.com", "password": PW })),
        )
        .await;
        assert_eq!(status, StatusCode::ACCEPTED);
        let code = authn::totp::generate(&authn::totp::Secret::from_bytes(SECRET), now());
        let (status, headers, body) = call(
            app,
            Method::POST,
            "/api/v1/auth/mfa/verify",
            Some(&cookie(&headers)),
            None,
            Some(json!({ "code": code.as_str() })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        (
            cookie(&headers),
            body["csrf_token"].as_str().unwrap().to_owned(),
        )
    }

    /// Ada with a confirmed authenticator, and Acme with one password that has
    /// a value, a TOTP secret and notes. Returns Acme's id and the password's.
    async fn setup(pool: &PgPool, master: &vault::MasterKey) -> (OrganizationId, String) {
        let new = model::NewUser::new("ada@example.com", "Ada", "", model::Role::Admin).unwrap();
        let ada = db::users::create(
            &mut pool.acquire().await.unwrap(),
            &new,
            &authn::hash_password(PW).unwrap(),
        )
        .await
        .unwrap();
        let auth = db::instance_keys::load_or_create(pool, master, db::instance_keys::AUTH)
            .await
            .unwrap();
        let sealed = auth.seal(SECRET, ada.id.as_uuid().as_bytes()).unwrap();
        assert!(
            db::mfa::start_enrollment(pool, ada.id, &sealed)
                .await
                .unwrap()
        );
        assert!(db::mfa::confirm(pool, ada.id, 1).await.unwrap());

        let app = app(pool, master).await;
        let (c, t) = sign_in(pool, &app).await;
        let (_, _, org) = call(
            &app,
            Method::POST,
            "/api/v1/organizations",
            Some(&c),
            Some(&t),
            Some(json!({ "name": "Acme" })),
        )
        .await;
        let short = org["short_id"].as_i64().unwrap();
        let (status, _, p) = call(
            &app,
            Method::POST,
            &format!("/api/v1/organizations/{short}/passwords"),
            Some(&c),
            Some(&t),
            Some(json!({
                "name": "Router", "password": VALUE, "notes": "Rack 2",
                "otp_secret": OTP,
            })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{p}");
        (
            org["id"].as_str().unwrap().parse().unwrap(),
            p["id"].as_str().unwrap().to_owned(),
        )
    }

    /// Everything opens through the API: signing in with the code, the value,
    /// the one-time code and the notes.
    async fn everything_opens(pool: &PgPool, master: &vault::MasterKey, password: &str) {
        let app = app(pool, master).await;
        let (c, t) = sign_in(pool, &app).await;
        let uri = format!("/api/v1/passwords/{password}");
        let (_, _, revealed) = call(
            &app,
            Method::POST,
            &format!("{uri}/reveal"),
            Some(&c),
            Some(&t),
            None,
        )
        .await;
        assert_eq!(revealed["password"], VALUE);
        let (status, _, _) = call(
            &app,
            Method::POST,
            &format!("{uri}/otp"),
            Some(&c),
            Some(&t),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let (_, _, detail) = call(&app, Method::GET, &uri, Some(&c), None, None).await;
        assert_eq!(detail["notes"], "Rack 2");
    }

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "papyrus-rotate-{}-{}-{name}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    #[sqlx::test(migrator = "db::MIGRATOR")]
    async fn every_rotation_keeps_everything_open_and_retires_the_old_key(pool: PgPool) {
        let (master, _) = vault::MasterKey::generate().unwrap();
        let (org, password) = setup(&pool, &master).await;
        let password_id: uuid::Uuid = password.parse().unwrap();
        everything_opens(&pool, &master, &password).await;
        let orgs_key = || async {
            db::instance_keys::load_or_create(&pool, &master, db::passwords::ORGANIZATIONS_KEY)
                .await
                .unwrap()
        };

        // An organization's data key.
        let old_data_key = db::passwords::organization_key(
            &mut pool.acquire().await.unwrap(),
            &orgs_key().await,
            org,
        )
        .await
        .unwrap();
        // The value, code secret and notes, and the copies its one saved
        // version keeps.
        assert_eq!(
            rotate_organization(&pool, &orgs_key().await, org)
                .await
                .unwrap(),
            6
        );
        everything_opens(&pool, &master, &password).await;
        let sealed = db::passwords::sealed_password(&pool, password_id)
            .await
            .unwrap()
            .unwrap();
        assert!(
            old_data_key
                .open(&sealed, &db::passwords::password_aad(password_id))
                .is_err()
        );

        // The organizations instance key.
        let old_orgs = orgs_key().await;
        assert_eq!(
            rotate_instance(&pool, &master, Purpose::Organizations)
                .await
                .unwrap(),
            1
        );
        everything_opens(&pool, &master, &password).await;
        let wrapped: Vec<u8> = sqlx::query_scalar("select wrapped_key from organization_keys")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(
            old_orgs
                .unwrap_key(&wrapped, org.as_uuid().as_bytes())
                .is_err()
        );

        // The auth instance key.
        let old_auth = db::instance_keys::load_or_create(&pool, &master, db::instance_keys::AUTH)
            .await
            .unwrap();
        assert_eq!(
            rotate_instance(&pool, &master, Purpose::Auth)
                .await
                .unwrap(),
            1
        );
        everything_opens(&pool, &master, &password).await;
        let (user, secret): (uuid::Uuid, Vec<u8>) =
            sqlx::query_as("select user_id, secret_sealed from user_totp")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert!(old_auth.open(&secret, user.as_bytes()).is_err());

        // The master key: the new file is created, never overwritten.
        let file = temp_path("new.key");
        assert_eq!(rotate_master(&pool, &master, &file).await.unwrap(), 2);
        let new_master = crate::keys::load_master_key(&file).unwrap();
        everything_opens(&pool, &new_master, &password).await;
        assert!(matches!(
            db::instance_keys::load_or_create(&pool, &master, db::instance_keys::AUTH).await,
            Err(db::instance_keys::KeyError::WrongMasterKey(_))
        ));
        let again = rotate_master(&pool, &new_master, &file).await.unwrap_err();
        assert!(
            format!("{again:#}").contains("never overwritten"),
            "{again:#}"
        );
        everything_opens(&pool, &new_master, &password).await;
        std::fs::remove_file(&file).unwrap();

        let audit: Vec<(String, Value)> = sqlx::query_as(
            "select action, detail from audit_log where action like 'keys.%' order by at, id",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        let actions: Vec<&str> = audit.iter().map(|(a, _)| a.as_str()).collect();
        assert_eq!(
            actions,
            [
                "keys.rotate_organization",
                "keys.rotate_instance",
                "keys.rotate_instance",
                "keys.rotate_master"
            ]
        );
        assert!(audit.iter().all(|(_, d)| d["via"] == "cli"), "{audit:?}");
    }

    /// Every sealed or wrapped byte the rotations touch.
    async fn snapshot(pool: &PgPool) -> Vec<Option<Vec<u8>>> {
        sqlx::query_scalar(
            "select wrapped_key from instance_keys
             union all select wrapped_key from organization_keys
             union all select secret_sealed from user_totp
             union all select password_sealed from passwords
             union all select otp_sealed from passwords
             union all select notes_sealed from passwords",
        )
        .fetch_all(pool)
        .await
        .unwrap()
    }

    #[sqlx::test(migrator = "db::MIGRATOR")]
    async fn a_failure_midway_changes_nothing(pool: PgPool) {
        let (master, _) = vault::MasterKey::generate().unwrap();
        let (org, password) = setup(&pool, &master).await;
        let orgs =
            db::instance_keys::load_or_create(&pool, &master, db::passwords::ORGANIZATIONS_KEY)
                .await
                .unwrap();

        // A second password whose secret does not open: the first is resealed
        // in the transaction before the second fails.
        sqlx::query(
            "insert into passwords (id, organization_id, name, kind, otp_sealed)
             values ('ffffffff-ffff-7fff-bfff-ffffffffffff', $1, 'Broken', 'general', $2)",
        )
        .bind(org.as_uuid())
        .bind(vec![0_u8; 48])
        .execute(&pool)
        .await
        .unwrap();
        let before = snapshot(&pool).await;
        assert!(rotate_organization(&pool, &orgs, org).await.is_err());
        assert_eq!(snapshot(&pool).await, before);

        // A TOTP secret that does not open, after Ada's that does.
        let new = model::NewUser::new("zed@example.com", "Zed", "", model::Role::ReadOnly).unwrap();
        let zed = db::users::create(
            &mut pool.acquire().await.unwrap(),
            &new,
            &authn::hash_password(PW).unwrap(),
        )
        .await
        .unwrap();
        sqlx::query("insert into user_totp (user_id, secret_sealed) values ($1, $2)")
            .bind(zed.id.as_uuid())
            .bind(vec![0_u8; 48])
            .execute(&pool)
            .await
            .unwrap();
        let before = snapshot(&pool).await;
        assert!(
            rotate_instance(&pool, &master, Purpose::Auth)
                .await
                .is_err()
        );
        assert_eq!(snapshot(&pool).await, before);

        // An instance key that does not unwrap, after one that does.
        sqlx::query("insert into instance_keys (purpose, wrapped_key) values ('zz', $1)")
            .bind(vec![0_u8; 72])
            .execute(&pool)
            .await
            .unwrap();
        let before = snapshot(&pool).await;
        let file = temp_path("unused.key");
        let err = rotate_master(&pool, &master, &file).await.unwrap_err();
        assert!(format!("{err:#}").contains("delete the unused"), "{err:#}");
        assert_eq!(snapshot(&pool).await, before);
        std::fs::remove_file(&file).unwrap();
        // The old key still opens everything.
        sqlx::query("delete from passwords where name = 'Broken'")
            .execute(&pool)
            .await
            .unwrap();
        everything_opens(&pool, &master, &password).await;
        let none: Vec<String> =
            sqlx::query_scalar("select action from audit_log where action like 'keys.%'")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert!(none.is_empty(), "{none:?}");
    }
}
