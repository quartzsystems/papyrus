// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! `papyrus serve`.

use std::net::SocketAddr;

use anyhow::{Context, Result};
use axum::{
    Router,
    extract::Request,
    http::{HeaderValue, header},
    middleware::{self, Next},
    response::Response,
};
use tower_http::{compression::CompressionLayer, trace::TraceLayer};

use crate::config::Config;

pub async fn run(config: Config) -> Result<()> {
    // Loaded and validated now so a missing or broken key stops startup. It
    // wraps the data keys that seal secrets.
    let master_key = crate::keys::load_master_key(&config.master_key_file)?;

    let url = config.database_url()?;
    crate::warn_unverified_tls(url);
    let pool = db::connect(url)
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

    // Before anything is served: stored passwords sealed the old way are
    // brought to the current sealing.
    let converted = db::passwords::convert_sealing(&pool, &organizations_key)
        .await
        .context("converting stored passwords to the current sealing; nothing was served")?;
    if converted != db::passwords::Conversion::default() {
        tracing::info!(
            resealed = converted.resealed,
            "stored passwords converted to the current sealing"
        );
    }

    tokio::spawn(purge_expired(pool.clone()));

    let state = api::AppState::new(pool.clone(), auth_key, organizations_key)
        .with_trusted_proxies(config.trusted_proxies.clone())
        .with_attachments_dir(config.attachments_dir());
    state.attachments.ensure().await.with_context(|| {
        format!(
            "creating the attachments directory {}",
            config.attachments_dir().display()
        )
    })?;
    // Files no attachment names any more: their organization was deleted, or
    // the server stopped between storing one and recording it.
    match state.attachments.sweep(&pool).await {
        Ok(0) => {}
        Ok(removed) => tracing::info!(removed, "removed attachment files nothing refers to"),
        Err(e) => tracing::warn!(error = %e, "the attachments directory could not be tidied"),
    }

    let app = router(state);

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

/// Everything `serve` answers: the API, the web UI, and the layers over both.
pub fn router(state: api::AppState) -> Router {
    crate::ui::attach(api::app(state))
        .layer(middleware::from_fn(security_headers))
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
}

/// The policy for the web UI and the API. Styles may be inline because
/// Mantine sets them at runtime; nothing else is.
pub const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; img-src 'self' data: blob:; \
    style-src 'self' 'unsafe-inline'; font-src 'self'; connect-src 'self'; \
    frame-ancestors 'none'; base-uri 'none'; form-action 'self'; object-src 'none'";

/// Headers every response carries unless its handler set its own.
const SECURITY_HEADERS: &[(&str, &str)] = &[
    ("content-security-policy", CONTENT_SECURITY_POLICY),
    (
        "strict-transport-security",
        "max-age=31536000; includeSubDomains",
    ),
    ("referrer-policy", "no-referrer"),
    ("x-content-type-options", "nosniff"),
    ("x-frame-options", "DENY"),
    (
        "permissions-policy",
        "camera=(), microphone=(), geolocation=()",
    ),
];

/// Adds [`SECURITY_HEADERS`], and `Cache-Control: no-store` to API responses
/// that say nothing about caching (pictures and logos keep theirs).
async fn security_headers(req: Request, next: Next) -> Response {
    let api = req.uri().path().starts_with("/api/");
    let mut res = next.run(req).await;
    let headers = res.headers_mut();
    for (name, value) in SECURITY_HEADERS {
        if !headers.contains_key(*name) {
            headers.insert(
                header::HeaderName::from_static(name),
                HeaderValue::from_static(value),
            );
        }
    }
    if api && !headers.contains_key(header::CACHE_CONTROL) {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    res
}

/// Deletes expired sessions, sign-in challenges and password reset links once
/// an hour.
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
        match db::password_resets::delete_expired(&pool).await {
            Ok(0) => {}
            Ok(n) => tracing::info!(removed = n, "purged expired password reset links"),
            Err(e) => tracing::warn!(error = %e, "purging expired password reset links failed"),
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use axum::{
        body::Body,
        http::{HeaderMap, Method, Request, StatusCode},
    };
    use http_body_util::BodyExt;
    use sqlx::PgPool;
    use tower::ServiceExt;

    use super::*;

    const PW: &str = "correct horse battery staple";

    async fn call(app: &Router, req: Request<Body>) -> (StatusCode, HeaderMap, Vec<u8>) {
        let res = app.clone().oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        let body = body.collect().await.unwrap().to_bytes().to_vec();
        (parts.status, parts.headers, body)
    }

    fn get(uri: &str, cookie: Option<&str>) -> Request<Body> {
        let mut req = Request::builder().method(Method::GET).uri(uri);
        if let Some(c) = cookie {
            req = req.header(header::COOKIE, c);
        }
        req.body(Body::empty()).unwrap()
    }

    fn assert_security_headers(headers: &HeaderMap, what: &str) {
        for (name, value) in SECURITY_HEADERS {
            assert_eq!(
                headers.get(*name).and_then(|v| v.to_str().ok()),
                Some(*value),
                "{what}: {name}"
            );
        }
    }

    #[sqlx::test(migrator = "db::MIGRATOR")]
    async fn every_response_carries_the_security_headers(pool: PgPool) {
        let state = api::AppState::new(
            pool.clone(),
            vault::DataKey::generate().unwrap(),
            vault::DataKey::generate().unwrap(),
        );
        let app = router(state);

        let new = model::NewUser::new("a@example.com", "A", "", model::Role::ReadOnly).unwrap();
        let hash = authn::hash_password(PW).unwrap();
        db::users::create(&mut pool.acquire().await.unwrap(), &new, &hash)
            .await
            .unwrap();
        let login = Request::builder()
            .method(Method::POST)
            .uri("/api/v1/auth/login")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({ "email": "a@example.com", "password": PW }).to_string(),
            ))
            .unwrap();
        let (status, headers, body) = call(&app, login).await;
        assert_eq!(status, StatusCode::OK);
        let cookie = headers
            .get(header::SET_COOKIE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(';').next())
            .unwrap()
            .to_owned();
        let csrf = serde_json::from_slice::<serde_json::Value>(&body).unwrap()["csrf_token"]
            .as_str()
            .unwrap()
            .to_owned();

        // The web UI (in a debug build, the Vite proxy's answer).
        let (_, headers, _) = call(&app, get("/", None)).await;
        assert_security_headers(&headers, "/");

        let (status, headers, _) = call(&app, get("/api/v1/health", None)).await;
        assert_eq!(status, StatusCode::OK);
        assert_security_headers(&headers, "health");
        assert_eq!(headers[header::CACHE_CONTROL], "no-store");

        let (status, headers, _) = call(&app, get("/api/v1/me", Some(&cookie))).await;
        assert_eq!(status, StatusCode::OK);
        assert_security_headers(&headers, "me");
        assert_eq!(headers[header::CACHE_CONTROL], "no-store");

        // A picture keeps its own caching and its stricter policy.
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend([1u8; 32]);
        let upload = Request::builder()
            .method(Method::PUT)
            .uri("/api/v1/me/avatar")
            .header(header::CONTENT_TYPE, "image/png")
            .header(header::COOKIE, &cookie)
            .header("x-csrf-token", &csrf)
            .body(Body::from(png))
            .unwrap();
        let (status, _, body) = call(&app, upload).await;
        assert_eq!(status, StatusCode::OK);
        let user: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let avatar = user["avatar_url"].as_str().unwrap().to_owned();
        let (status, headers, _) = call(&app, get(&avatar, Some(&cookie))).await;
        assert_eq!(status, StatusCode::OK);
        assert!(
            headers[header::CACHE_CONTROL]
                .to_str()
                .unwrap()
                .contains("immutable")
        );
        assert_eq!(
            headers[header::CONTENT_SECURITY_POLICY],
            "default-src 'none'; sandbox"
        );
        assert_eq!(headers[header::X_FRAME_OPTIONS], "DENY");
    }
}
