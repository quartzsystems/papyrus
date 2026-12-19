// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Branding (logo, accent, corners, site URL) and the SMTP settings.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode, header};
use common::{Session, TestApp};
use serde_json::json;
use sqlx::PgPool;

const PW: &str = "correct horse battery staple";

fn png(fill: u8) -> Vec<u8> {
    let mut data = b"\x89PNG\r\n\x1a\n".to_vec();
    data.extend([fill; 32]);
    data
}

async fn people(app: &TestApp) -> (Session, Session) {
    app.create_named_user("ann@example.com", PW, model::Role::Admin, "Ann", "Admin")
        .await;
    app.create_named_user("ed@example.com", PW, model::Role::Editor, "Ed", "Editor")
        .await;
    (
        app.login("ann@example.com", PW).await,
        app.login("ed@example.com", PW).await,
    )
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn branding_is_public_and_changed_by_administrators(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (ann, ed) = people(&app).await;

    // Signed out, the sign-in page still learns the look: Papyrus's at first.
    let (status, look) = app.get("/api/v1/branding").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        look,
        json!({ "accent": null, "radius": "xs", "logo_url": null, "password_reset": false })
    );

    let change = json!({
        "accent": "#3B82F6",
        "radius": "md",
        "site_url": "https://Papyrus.Example.com/",
    });
    let res = app
        .send(
            Method::PUT,
            "/api/v1/settings/branding",
            Some(change.clone()),
            &ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = app
        .send(Method::PUT, "/api/v1/settings/branding", Some(change), &ann)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    assert_eq!(res.json()["accent"], "#3b82f6");
    assert_eq!(res.json()["site_url"], "https://papyrus.example.com");
    let (_, look) = app.get("/api/v1/branding").await;
    assert_eq!(look["accent"], "#3b82f6");
    assert_eq!(look["radius"], "md");
    // The site URL is for administrators and e-mail, not for everyone.
    assert!(look.get("site_url").is_none());

    let res = app
        .send(
            Method::PUT,
            "/api/v1/settings/branding",
            Some(json!({ "radius": "xs", "site_url": "papyrus.example.com" })),
            &ann,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    // A logo of its own, served to anyone and cached for good.
    let res = app
        .request_bytes(
            Method::PUT,
            "/api/v1/settings/branding/logo",
            "image/png",
            png(7),
            &[("cookie", &ann.cookie), ("x-csrf-token", &ann.csrf)],
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    let url = res.json()["logo_url"].as_str().unwrap().to_owned();
    assert!(url.starts_with("/api/v1/branding/logo?v="));
    let res = app.request(Method::GET, &url, None, &[]).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.content_type(), "image/png");
    assert_eq!(res.body, png(7));
    assert!(
        res.headers[header::CACHE_CONTROL]
            .to_str()
            .unwrap()
            .contains("immutable")
    );
    let (_, look) = app.get("/api/v1/branding").await;
    assert_eq!(look["logo_url"], url.as_str());

    let res = app
        .send(Method::DELETE, "/api/v1/settings/branding/logo", None, &ann)
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert!(res.json()["logo_url"].is_null());
    let res = app
        .request(Method::GET, "/api/v1/branding/logo", None, &[])
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    let actions: Vec<String> = sqlx::query_scalar(
        "select action from audit_log where resource_type = 'settings' order by id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        actions,
        [
            "settings.update",
            "settings.logo_set",
            "settings.logo_remove"
        ]
    );
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn smtp_settings_keep_the_password_sealed(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (ann, ed) = people(&app).await;
    let (status, shown) = app.get_as("/api/v1/settings/email", &ann).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(shown["enabled"], false);
    assert_eq!(shown["port"], 587);
    assert_eq!(shown["security"], "starttls");
    assert_eq!(shown["password_set"], false);
    let (status, _) = app.get_as("/api/v1/settings/email", &ed).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let mut settings = json!({
        "enabled": true,
        "host": "smtp.example.com",
        "port": 587,
        "security": "starttls",
        "auth": "password",
        "username": "papyrus@example.com",
        "from_address": "Papyrus@Example.com",
        "from_name": "Papyrus",
    });
    // Signing in with a password needs one.
    let res = app
        .send(
            Method::PUT,
            "/api/v1/settings/email",
            Some(settings.clone()),
            &ann,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    settings["password"] = json!("s3cret-smtp-pass");
    let res = app
        .send(
            Method::PUT,
            "/api/v1/settings/email",
            Some(settings.clone()),
            &ann,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    assert_eq!(res.json()["password_set"], true);
    assert_eq!(res.json()["from_address"], "papyrus@example.com");
    assert!(res.json().get("password").is_none());

    // Stored sealed: neither the settings nor the audit log hold it.
    let stored: String = sqlx::query_scalar("select value::text from settings where key = 'email'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!stored.contains("s3cret"));
    let audit: String = sqlx::query_scalar(
        "select string_agg(detail::text, ' ') from audit_log where resource_type = 'settings'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!audit.contains("s3cret") && !audit.contains("password_sealed"));

    // Saved again without one, it keeps the password.
    settings.as_object_mut().unwrap().remove("password");
    settings["from_name"] = json!("IT Docs");
    let res = app
        .send(
            Method::PUT,
            "/api/v1/settings/email",
            Some(settings.clone()),
            &ann,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json()["password_set"], true);

    // A test message to a server that is not there says why it failed.
    settings["host"] = json!("127.0.0.1");
    settings["port"] = json!(9);
    settings["security"] = json!("none");
    settings["auth"] = json!("none");
    let res = app
        .send(
            Method::PUT,
            "/api/v1/settings/email",
            Some(settings.clone()),
            &ann,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json()["password_set"], false);
    let res = app
        .send(
            Method::POST,
            "/api/v1/settings/email/test",
            Some(json!({ "to": "ann@example.com" })),
            &ann,
        )
        .await;
    assert_eq!(res.status, StatusCode::BAD_GATEWAY, "{}", res.json());

    // Turned off, nothing is sent.
    settings["enabled"] = json!(false);
    app.send(Method::PUT, "/api/v1/settings/email", Some(settings), &ann)
        .await;
    let res = app
        .send(
            Method::POST,
            "/api/v1/settings/email/test",
            Some(json!({ "to": "ann@example.com" })),
            &ann,
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
}
