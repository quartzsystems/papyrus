// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::TestApp;
use sqlx::PgPool;

const PW: &str = "correct horse battery staple";
const PING: &str = "/api/v1/admin/ping";

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn admin_ping_is_for_admins_only(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("admin@example.com", PW, model::Role::Admin)
        .await;
    app.create_user("member@example.com", PW, model::Role::ReadOnly)
        .await;

    let admin = app.login("admin@example.com", PW).await;
    let res = app.send(Method::GET, PING, None, &admin).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert!(res.body.is_empty());

    let member = app.login("member@example.com", PW).await;
    let res = app.send(Method::GET, PING, None, &member).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(res.content_type(), "application/problem+json");
    assert_eq!(res.json()["code"], "forbidden");

    let res = app.request(Method::GET, PING, None, &[]).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.content_type(), "application/problem+json");
}
