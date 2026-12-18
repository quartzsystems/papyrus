// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! `papyrus db ...`: destructive database maintenance, used by uninstall.sh.
//!
//! Exit codes, so a script can choose its next step:
//!
//! | code | meaning                                                        |
//! |------|----------------------------------------------------------------|
//! | 0    | done (for `drop`, also: the database did not exist)            |
//! | 1    | failed for another reason                                      |
//! | 2    | refused: `--yes` missing, or the database name is not allowed |
//! | 3    | permission denied: reachable, but the role may not do this     |
//! | 4    | unreachable: the server cannot be reached or refused the login |
//! | 5    | refused: papyrus.service is running                            |

use std::{path::Path, process::ExitCode};

use clap::Subcommand;
use db::maintenance::{self, Dropped, MaintenanceError};

use crate::config::Config;

pub const EXIT_FAILED: u8 = 1;
pub const EXIT_REFUSED: u8 = 2;
pub const EXIT_PERMISSION_DENIED: u8 = 3;
pub const EXIT_UNREACHABLE: u8 = 4;
pub const EXIT_SERVICE_RUNNING: u8 = 5;

#[derive(Debug, Subcommand)]
pub enum DbCommand {
    /// Print the configured database's name, host, port and role (never the
    /// password) as key=value lines
    Info,
    /// Drop the configured database: DROP DATABASE ... WITH (FORCE), run from
    /// the "postgres" maintenance database. Deletes all data
    Drop {
        /// Confirm that the database and all its data are to be deleted
        #[arg(long)]
        yes: bool,
    },
    /// Drop every object Papyrus created in the configured database, in one
    /// transaction, leaving it empty. Deletes all data
    Wipe {
        /// Confirm that all data in the database is to be deleted
        #[arg(long)]
        yes: bool,
    },
}

pub async fn run(config: &Config, command: DbCommand) -> ExitCode {
    match execute(config, command).await {
        Ok(()) => ExitCode::SUCCESS,
        Err((code, message)) => {
            eprintln!("papyrus db: {message}");
            ExitCode::from(code)
        }
    }
}

type Outcome = Result<(), (u8, String)>;

async fn execute(config: &Config, command: DbCommand) -> Outcome {
    let url = config
        .database_url()
        .map_err(|e| (EXIT_FAILED, e.to_string()))?;
    let options: db::PgConnectOptions = url
        .parse()
        .map_err(|e| (EXIT_FAILED, format!("database_url is not a valid URL: {e}")))?;
    let target = maintenance::target(&options).map_err(failure)?;

    let yes = match command {
        DbCommand::Info => {
            println!("database={}", target.database);
            println!("host={}", target.host);
            println!("port={}", target.port);
            println!("user={}", target.username);
            println!("local={}", if target.local { "yes" } else { "no" });
            return Ok(());
        }
        DbCommand::Drop { yes } | DbCommand::Wipe { yes } => yes,
    };
    if !yes {
        return Err((
            EXIT_REFUSED,
            format!("this deletes all data in {target}; pass --yes to confirm"),
        ));
    }
    if service_running() {
        return Err((
            EXIT_SERVICE_RUNNING,
            "papyrus.service is running; stop it first (systemctl stop papyrus)".into(),
        ));
    }

    match command {
        DbCommand::Drop { .. } => match maintenance::drop_database(&options).await {
            Ok(Dropped::Dropped) => println!("dropped {target}"),
            Ok(Dropped::DidNotExist) => println!("{target} does not exist; nothing to drop"),
            Err(e) => return Err(failure(e)),
        },
        DbCommand::Wipe { .. } => match maintenance::wipe(&options).await {
            Ok(n) => println!("wiped {target}: dropped {n} objects; the empty database remains"),
            Err(e) => return Err(failure(e)),
        },
        DbCommand::Info => {}
    }
    Ok(())
}

fn failure(e: MaintenanceError) -> (u8, String) {
    let code = match e {
        MaintenanceError::Refused(_) => EXIT_REFUSED,
        MaintenanceError::PermissionDenied(_) => EXIT_PERMISSION_DENIED,
        MaintenanceError::Unreachable(_) => EXIT_UNREACHABLE,
        MaintenanceError::Failed(_) => EXIT_FAILED,
    };
    (code, e.to_string())
}

/// Whether systemd reports papyrus.service as active. False where systemd is
/// not running (containers, development machines).
pub(crate) fn service_running() -> bool {
    if !Path::new("/run/systemd/system").exists() {
        return false;
    }
    std::process::Command::new("systemctl")
        .args(["is-active", "--quiet", "papyrus.service"])
        .status()
        .is_ok_and(|s| s.success())
}
