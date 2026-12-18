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
        /// Display name [default: the part of the e-mail before '@']
        #[arg(long)]
        name: Option<String>,
    },
}

pub async fn run(config: &Config, command: AdminCommand) -> Result<()> {
    match command {
        AdminCommand::Create { email, name } => create(config, &email, name.as_deref()).await,
    }
}

async fn create(config: &Config, email: &str, name: Option<&str>) -> Result<()> {
    let default_name = email.split('@').next().unwrap_or(email);
    let new = model::NewUser::new(email, name.unwrap_or(default_name), model::Role::Admin)?;

    let password = read_password()?;
    authn::check_password_policy(&password)?;
    let hash = tokio::task::spawn_blocking(move || authn::hash_password(&password)).await??;

    let pool = db::connect(config.database_url()?)
        .await
        .context("connecting to the database")?;
    let schema = db::migrate::status(&pool).await?;
    if !schema.is_up_to_date() {
        bail!("{schema}");
    }

    let mut tx = pool.begin().await?;
    let user = match db::users::create(&mut *tx, &new, &hash).await {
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

    println!("created administrator {} ({})", user.email, user.id);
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
