// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The `papyrus` binary.

mod admin;
mod config;
mod db_cmd;
mod keys;
mod keys_cmd;
mod serve;
mod telemetry;
mod ui;

use std::{path::PathBuf, process::ExitCode};

use anyhow::Result;
use clap::{Parser, Subcommand};

use crate::config::Config;

#[derive(Debug, Parser)]
#[command(
    name = "papyrus",
    version = release::LONG_VERSION,
    about = "Self-hosted IT documentation platform"
)]
struct Cli {
    /// Configuration file [default: /etc/papyrus/config.toml]
    #[arg(long, global = true, env = "PAPYRUS_CONFIG", value_name = "FILE")]
    config: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Serve the API and web UI (refuses to start if the schema is not current)
    Serve,
    /// Apply pending database migrations
    Migrate,
    /// Print the OpenAPI document (JSON) to standard output
    Openapi,
    /// Instance administration
    Admin {
        #[command(subcommand)]
        command: admin::AdminCommand,
    },
    /// Database maintenance for uninstalling (drop, wipe)
    Db {
        #[command(subcommand)]
        command: db_cmd::DbCommand,
    },
    /// Key rotation: the master key, an instance key or an organization's key
    Keys {
        #[command(subcommand)]
        command: keys_cmd::KeysCommand,
    },
}

fn main() -> Result<ExitCode> {
    let cli = Cli::parse();
    if let Command::Openapi = cli.command {
        println!("{}", api::openapi().to_pretty_json()?);
        return Ok(ExitCode::SUCCESS);
    }
    let config = Config::load(cli.config.as_deref())?;
    telemetry::init(config.log_format);

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        match cli.command {
            Command::Serve => serve::run(config).await.map(|()| ExitCode::SUCCESS),
            Command::Migrate => migrate(&config).await.map(|()| ExitCode::SUCCESS),
            Command::Admin { command } => admin::run(&config, command)
                .await
                .map(|()| ExitCode::SUCCESS),
            Command::Db { command } => Ok(db_cmd::run(&config, command).await),
            Command::Keys { command } => Ok(keys_cmd::run(&config, command).await),
            Command::Openapi => Ok(ExitCode::SUCCESS),
        }
    })
}

/// Says so, at error level, when the database is on another machine and the
/// connection does not verify it; starts anyway, so existing installs keep
/// working.
fn warn_unverified_tls(database_url: &str) {
    if let Some(line) = db::maintenance::tls_warning(database_url) {
        tracing::error!("{line}");
    }
}

async fn migrate(config: &Config) -> Result<()> {
    let url = config.database_url()?;
    warn_unverified_tls(url);
    let pool = db::connect(url).await?;
    let before = db::migrate::status(&pool).await?;
    if let db::SchemaStatus::Mismatch { reason } = &before {
        anyhow::bail!("refusing to migrate: {reason}");
    }
    db::migrate::run(&pool).await?;
    let after = db::migrate::status(&pool).await?;
    tracing::info!(before = %before, after = %after, "migrations applied");
    Ok(())
}
