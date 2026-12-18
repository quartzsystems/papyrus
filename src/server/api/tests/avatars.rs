// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode, header};
use common::{Session, TestApp};
use sqlx::PgPool;

const PW: &str = "correct horse battery staple";
const MINE: &str = "/api/v1/me/avatar";

fn png(fill: u8) -> Vec<u8> {
    let mut data = b"\x89PNG\r\n\x1a\n".to_vec();
    data.extend([fill; 32]);
    data
}

async fn upload(app: &TestApp, s: &Session, body: Vec<u8>) -> common::TestResponse {
    app.request_bytes(
        Method::PUT,
        MINE,
        "image/png",
        body,
        &[("cookie", &s.cookie), ("x-csrf-token", &s.csrf)],
    )
    .await
}

async fn me(app: &TestApp, s: &Session) -> serde_json::Value {
    app.send(Method::GET, "/api/v1/me", None, s).await.json()["user"].clone()
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn set_show_replace_and_remove(pool: PgPool) {
    let app = TestApp::new(pool);
    let ada = app
        .create_user("ada@example.com", PW, model::Role::ReadOnly)
        .await;
    app.create_user("grace@example.com", PW, model::Role::ReadOnly)
        .await;
    let s = app.login("ada@example.com", PW).await;

    // Everyone starts with the default picture.
    let user = me(&app, &s).await;
    assert!(user.as_object().unwrap().contains_key("avatar_url"));
    assert!(user["avatar_url"].is_null());
    let res = app
        .send(
            Method::GET,
            &format!("/api/v1/users/{}/avatar", ada.id),
            None,
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    let res = upload(&app, &s, png(1)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    let first = res.json()["avatar_url"].as_str().unwrap().to_owned();
    assert!(first.starts_with(&format!("/api/v1/users/{}/avatar?v=", ada.id)));
    assert_eq!(me(&app, &s).await["avatar_url"], first.as_str());

    // Another user sees it, served as the type read from the file.
    let grace = app.login("grace@example.com", PW).await;
    let res = app.send(Method::GET, &first, None, &grace).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.content_type(), "image/png");
    assert_eq!(res.body, png(1));
    assert_eq!(res.headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert!(
        res.headers[header::CACHE_CONTROL]
            .to_str()
            .unwrap()
            .contains("immutable")
    );

    // Replacing changes the URL, so cached copies are not reused.
    let res = upload(&app, &s, png(2)).await;
    let second = res.json()["avatar_url"].as_str().unwrap().to_owned();
    assert_ne!(first, second);
    assert_eq!(
        app.send(Method::GET, &second, None, &grace).await.body,
        png(2)
    );

    let res = app.send(Method::DELETE, MINE, None, &s).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert!(me(&app, &s).await["avatar_url"].is_null());
    assert_eq!(
        app.send(Method::GET, &second, None, &grace).await.status,
        StatusCode::NOT_FOUND
    );
    // Removing again is fine and changes nothing.
    assert_eq!(
        app.send(Method::DELETE, MINE, None, &s).await.status,
        StatusCode::NO_CONTENT
    );

    let audit = db::audit::for_resource(&app.pool, "user", ada.id.as_uuid())
        .await
        .unwrap();
    let actions: Vec<_> = audit.iter().map(|r| r.action.as_str()).collect();
    assert_eq!(
        actions,
        ["user.avatar_set", "user.avatar_set", "user.avatar_remove"]
    );
    assert_eq!(audit[0].detail["content_type"], "image/png");
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn refuses_other_files_and_large_ones(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("ada@example.com", PW, model::Role::ReadOnly)
        .await;
    let s = app.login("ada@example.com", PW).await;

    // Claimed as PNG, but SVG: the bytes decide.
    let res = upload(
        &app,
        &s,
        br#"<svg xmlns="http://www.w3.org/2000/svg"/>"#.to_vec(),
    )
    .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.content_type(), "application/problem+json");

    let mut big = png(0);
    big.resize(model::MAX_AVATAR_BYTES + 1, 0);
    let res = upload(&app, &s, big).await;
    assert_eq!(res.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(res.json()["code"], "too_large");

    let res = upload(&app, &s, Vec::new()).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(me(&app, &s).await["avatar_url"].is_null());
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn needs_a_session_and_the_csrf_token(pool: PgPool) {
    let app = TestApp::new(pool);
    let ada = app
        .create_user("ada@example.com", PW, model::Role::ReadOnly)
        .await;
    let s = app.login("ada@example.com", PW).await;

    let res = app
        .request_bytes(Method::PUT, MINE, "image/png", png(1), &[])
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    let res = app
        .request_bytes(
            Method::PUT,
            MINE,
            "image/png",
            png(1),
            &[("cookie", &s.cookie)],
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = app
        .request(
            Method::GET,
            &format!("/api/v1/users/{}/avatar", ada.id),
            None,
            &[],
        )
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert!(me(&app, &s).await["avatar_url"].is_null());
}
