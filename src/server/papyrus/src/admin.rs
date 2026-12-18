// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! `papyrus admin ...`: instance administration from the command line.

use std::io::{BufRead, IsTerminal};

use anyhow::{Context, Result, bail};
use clap::Subcommand;

use crate::config::Config;

#[derive(Debug, Subcommand)]
pub enum AdminCommand {
    /// Create an administrator account
    ///
    /// The password is prompted for on a terminal, or read as one line from
    /// standard input otherwise.
    Create {
        /// E-mail address used to sign in
        #[arg(long)]
        email: String,
        /// First name (required, not empty)
        #[arg(long)]
        first_name: String,
        /// Last name (may be empty: --last-name "")
        #[arg(long)]
        last_name: String,
    },
    /// Turn off a user's two-factor authentication and sign them out
    ///
    /// For someone locked out after losing their authenticator and recovery
    /// codes. They can sign in with their password alone afterwards, and set
    /// up a new authenticator (at once, if the instance requires it).
    ResetMfa {
        /// E-mail address of the user
        #[arg(long)]
        email: String,
    },
    /// Give a user a temporary password and sign them out
    ///
    /// For someone who forgot theirs. They must choose a new one when they
    /// sign in with it, and it stops working after seven days. The password
    /// is prompted for on a terminal, or read as one line from standard input
    /// otherwise.
    ResetPassword {
        /// E-mail address of the user
        #[arg(long)]
        email: String,
    },
}

pub async fn run(config: &Config, command: AdminCommand) -> Result<()> {
    match command {
        AdminCommand::Create {
            email,
            first_name,
            last_name,
        } => create(config, &email, &first_name, &last_name).await,
        AdminCommand::ResetMfa { email } => reset_mfa(config, &email).await,
        AdminCommand::ResetPassword { email } => {
            let pool = connect(config).await?;
            let password = read_password()?;
            reset_password_in(&pool, &email, password).await
        }
    }
}

/// `reset-password` against an open pool.
pub async fn reset_password_in(pool: &db::PgPool, email: &str, password: String) -> Result<()> {
    let email = model::Email::parse(email)?;
    let policy = db::settings::security(pool).await?.password_policy;
    authn::check_password_policy(&password)?;
    policy.check(&password)?;
    let hash = tokio::task::spawn_blocking(move || authn::hash_password(&password)).await??;

    let mut tx = pool.begin().await?;
    let Some(creds) = db::users::find_credentials(&mut *tx, &email).await? else {
        bail!("there is no active user with the e-mail address {email}");
    };
    let user = db::users::get_active_for_update(&mut *tx, creds.user.id).await?;
    db::users::set_password(
        &mut *tx,
        user.id,
        &hash,
        db::users::PasswordOrigin::Temporary,
    )
    .await?;
    let sessions = db::sessions::delete_for_user(&mut *tx, user.id).await?;
    let challenges = db::mfa::delete_challenges_for_user(&mut *tx, user.id).await?;
    db::audit::record(
        &mut *tx,
        &db::audit::Entry {
            actor_id: None,
            organization_id: None,
            action: "user.password_reset",
            resource_type: "user",
            resource_id: Some(user.id.as_uuid()),
            ip: None,
            detail: serde_json::json!({
                "via": "cli",
                "email": user.email.as_str(),
                "sessions_ended": sessions,
                "challenges_ended": challenges,
            }),
        },
    )
    .await?;
    tx.commit().await?;
    println!(
        "set a temporary password for {email}, valid for {} days; signed out of {sessions} session(s)",
        db::users::TEMPORARY_PASSWORD_DAYS
    );
    Ok(())
}

/// Connects and refuses to work on a schema that is not current.
async fn connect(config: &Config) -> Result<db::PgPool> {
    let pool = db::connect(config.database_url()?)
        .await
        .context("connecting to the database")?;
    let schema = db::migrate::status(&pool).await?;
    if !schema.is_up_to_date() {
        bail!("{schema}");
    }
    Ok(pool)
}

async fn create(config: &Config, email: &str, first_name: &str, last_name: &str) -> Result<()> {
    let new = model::NewUser::new(email, first_name, last_name, model::Role::Admin)?;

    let pool = connect(config).await?;
    let policy = db::settings::security(&pool).await?.password_policy;

    let password = read_password()?;
    authn::check_password_policy(&password)?;
    policy.check(&password)?;
    let hash = tokio::task::spawn_blocking(move || authn::hash_password(&password)).await??;

    let mut tx = pool.begin().await?;
    let user = match db::users::create(&mut tx, &new, &hash).await {
        Ok(user) => user,
        Err(db::Error::Conflict(msg)) => bail!("{msg}"),
        Err(e) => return Err(e.into()),
    };
    db::audit::record(
        &mut *tx,
        &db::audit::Entry {
            actor_id: None,
            organization_id: None,
            action: "user.create",
            resource_type: "user",
            resource_id: Some(user.id.as_uuid()),
            ip: None,
            detail: serde_json::json!({ "role": user.role.as_str(), "via": "cli" }),
        },
    )
    .await?;
    tx.commit().await?;

    let full_name = format!("{} {}", user.first_name, user.last_name);
    println!(
        "created administrator {} <{}> ({})",
        full_name.trim_end(),
        user.email,
        user.id
    );
    Ok(())
}

pub async fn reset_mfa(config: &Config, email: &str) -> Result<()> {
    let pool = connect(config).await?;
    reset_mfa_in(&pool, email).await
}

/// `reset-mfa` against an open pool.
pub async fn reset_mfa_in(pool: &db::PgPool, email: &str) -> Result<()> {
    let email = model::Email::parse(email)?;
    let mut tx = pool.begin().await?;
    let Some(creds) = db::users::find_credentials(&mut *tx, &email).await? else {
        bail!("there is no active user with the e-mail address {email}");
    };
    let user = db::users::get_active_for_update(&mut *tx, creds.user.id).await?;
    let removed = db::mfa::remove_all(&mut tx, user.id).await?;
    let sessions = db::sessions::delete_for_user(&mut *tx, user.id).await?;
    db::audit::record(
        &mut *tx,
        &db::audit::Entry {
            actor_id: None,
            organization_id: None,
            action: "mfa.reset",
            resource_type: "user",
            resource_id: Some(user.id.as_uuid()),
            ip: None,
            detail: serde_json::json!({
                "via": "cli",
                "email": user.email.as_str(),
                "had_mfa": removed.had_mfa,
                "sessions_ended": sessions,
            }),
        },
    )
    .await?;
    tx.commit().await?;
    if removed.had_mfa {
        println!(
            "turned off two-factor authentication for {email}; signed out of {sessions} session(s)"
        );
    } else {
        println!("{email} had no two-factor authentication; signed out of {sessions} session(s)");
    }
    Ok(())
}

fn read_password() -> Result<String> {
    if std::io::stdin().is_terminal() {
        let first = rpassword::prompt_password("Password: ")?;
        let second = rpassword::prompt_password("Repeat password: ")?;
        if first != second {
            bail!("the passwords do not match");
        }
        Ok(first)
    } else {
        let mut line = String::new();
        std::io::stdin().lock().read_line(&mut line)?;
        let password = line.trim_end_matches(['\r', '\n']).to_owned();
        if password.is_empty() {
            bail!("no password on standard input");
        }
        Ok(password)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[sqlx::test(migrator = "db::MIGRATOR")]
    async fn reset_mfa_clears_the_factor_and_is_audited(pool: db::PgPool) {
        let new = model::NewUser::new("lost@example.com", "Lost", "", model::Role::Editor).unwrap();
        let user = db::users::create(&mut pool.acquire().await.unwrap(), &new, "h")
            .await
            .unwrap();
        db::mfa::start_enrollment(&pool, user.id, b"sealed")
            .await
            .unwrap();
        db::mfa::confirm(&pool, user.id, 1).await.unwrap();
        db::mfa::replace_recovery_codes(&mut pool.acquire().await.unwrap(), user.id, &[[1; 32]])
            .await
            .unwrap();
        assert!(db::users::get(&pool, user.id).await.unwrap().mfa_enabled);

        reset_mfa_in(&pool, "Lost@Example.com").await.unwrap();
        assert!(!db::users::get(&pool, user.id).await.unwrap().mfa_enabled);
        assert_eq!(
            db::mfa::recovery_codes_remaining(&pool, user.id)
                .await
                .unwrap(),
            0
        );
        let (action, actor, detail): (String, Option<uuid::Uuid>, serde_json::Value) =
            sqlx::query_as("select action, actor_id, detail from audit_log where resource_id = $1")
                .bind(user.id.as_uuid())
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(action, "mfa.reset");
        assert_eq!(actor, None);
        assert_eq!(detail["via"], "cli");
        assert_eq!(detail["had_mfa"], true);

        assert!(reset_mfa_in(&pool, "nobody@example.com").await.is_err());
    }

    #[sqlx::test(migrator = "db::MIGRATOR")]
    async fn reset_password_sets_a_temporary_one_and_is_audited(pool: db::PgPool) {
        let new = model::NewUser::new("forgot@example.com", "F", "", model::Role::Editor).unwrap();
        let hash = authn::hash_password("the old password!").unwrap();
        let user = db::users::create(&mut pool.acquire().await.unwrap(), &new, &hash)
            .await
            .unwrap();
        db::sessions::create(
            &pool,
            &db::sessions::NewSession {
                token_hash: &[3; 32],
                user_id: user.id,
                csrf_token: "c",
                ip: None,
                user_agent: None,
                expires_at: time::OffsetDateTime::now_utc() + time::Duration::hours(1),
            },
        )
        .await
        .unwrap();

        // The policy applies here too.
        assert!(
            reset_password_in(&pool, "forgot@example.com", "short".into())
                .await
                .is_err()
        );
        reset_password_in(&pool, "Forgot@Example.com", "a brand new password".into())
            .await
            .unwrap();
        let email = model::Email::parse("forgot@example.com").unwrap();
        let creds = db::users::find_credentials(&pool, &email)
            .await
            .unwrap()
            .unwrap();
        assert!(authn::verify_password(
            "a brand new password",
            &creds.password_hash
        ));
        assert!(creds.password_change_required);
        let left = creds.password_expires_at.unwrap() - time::OffsetDateTime::now_utc();
        assert!(left > time::Duration::days(6) && left <= time::Duration::days(7));
        assert!(
            db::sessions::find_active(&pool, &[3; 32])
                .await
                .unwrap()
                .is_none()
        );
        let detail: serde_json::Value = sqlx::query_scalar(
            "select detail from audit_log where action = 'user.password_reset' and resource_id = $1",
        )
        .bind(user.id.as_uuid())
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(detail["via"], "cli");
        assert_eq!(detail["sessions_ended"], 1);
        assert!(!detail.to_string().contains("brand new"));
        assert!(
            reset_password_in(&pool, "nobody@example.com", "a brand new password".into())
                .await
                .is_err()
        );
    }
}
