// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! `papyrus serve`.

use std::net::SocketAddr;

use anyhow::{Context, Result};
use tower_http::{compression::CompressionLayer, trace::TraceLayer};

use crate::config::Config;

pub async fn run(config: Config) -> Result<()> {
    // Loaded and validated now so a missing or broken key stops startup. It
    // wraps the data keys that seal secrets.
    let master_key = crate::keys::load_master_key(&config.master_key_file)?;

    let pool = db::connect(config.database_url()?)
        .await
        .context("connecting to the database")?;
    let schema = db::migrate::status(&pool).await?;
    if !schema.is_up_to_date() {
        anyhow::bail!("{schema}; refusing to serve");
    }

    let context = || {
        format!(
            "loading the instance keys with {}",
            config.master_key_file.display()
        )
    };
    let auth_key = db::instance_keys::load_or_create(&pool, &master_key, db::instance_keys::AUTH)
        .await
        .with_context(context)?;
    let organizations_key =
        db::instance_keys::load_or_create(&pool, &master_key, db::passwords::ORGANIZATIONS_KEY)
            .await
            .with_context(context)?;
    drop(master_key);

    tokio::spawn(purge_expired(pool.clone()));

    let app = crate::ui::attach(api::app(api::AppState::new(
        pool,
        auth_key,
        organizations_key,
    )))
    .layer(CompressionLayer::new())
    .layer(TraceLayer::new_for_http());

    let listener = tokio::net::TcpListener::bind(config.listen)
        .await
        .with_context(|| format!("binding {}", config.listen))?;
    tracing::info!(
        version = release::VERSION,
        build_id = release::BUILD_ID,
        listen = %config.listen,
        "papyrus is serving"
    );

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;

    tracing::info!("papyrus stopped");
    Ok(())
}

/// Deletes expired sessions and sign-in challenges once an hour.
async fn purge_expired(pool: db::PgPool) {
    let mut tick = tokio::time::interval(std::time::Duration::from_secs(3600));
    loop {
        tick.tick().await;
        match db::sessions::delete_expired(&pool).await {
            Ok(0) => {}
            Ok(n) => tracing::info!(removed = n, "purged expired sessions"),
            Err(e) => tracing::warn!(error = %e, "purging expired sessions failed"),
        }
        match db::mfa::delete_expired_challenges(&pool).await {
            Ok(0) => {}
            Ok(n) => tracing::info!(removed = n, "purged expired sign-in challenges"),
            Err(e) => tracing::warn!(error = %e, "purging expired sign-in challenges failed"),
        }
    }
}

/// Resolves on Ctrl-C or SIGTERM (what systemd sends on stop).
async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(e) = tokio::signal::ctrl_c().await {
            tracing::error!(error = %e, "cannot listen for Ctrl-C");
            std::future::pending::<()>().await;
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(e) => {
                tracing::error!(error = %e, "cannot listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("shutdown requested, draining connections");
}
