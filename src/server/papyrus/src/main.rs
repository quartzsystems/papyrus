// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The `papyrus` binary.

mod admin;
mod config;
mod keys;
mod serve;
mod telemetry;
mod ui;

use std::path::PathBuf;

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
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    if let Command::Openapi = cli.command {
        println!("{}", api::openapi().to_pretty_json()?);
        return Ok(());
    }
    let config = Config::load(cli.config.as_deref())?;
    telemetry::init(config.log_format);

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        match cli.command {
            Command::Serve => serve::run(config).await,
            Command::Migrate => migrate(&config).await,
            Command::Admin { command } => admin::run(&config, command).await,
            Command::Openapi => Ok(()),
        }
    })
}

async fn migrate(config: &Config) -> Result<()> {
    let pool = db::connect(config.database_url()?).await?;
    let before = db::migrate::status(&pool).await?;
    if let db::SchemaStatus::Mismatch { reason } = &before {
        anyhow::bail!("refusing to migrate: {reason}");
    }
    db::migrate::run(&pool).await?;
    let after = db::migrate::status(&pool).await?;
    tracing::info!(before = %before, after = %after, "migrations applied");
    Ok(())
}
