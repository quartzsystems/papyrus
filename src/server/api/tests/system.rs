// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::StatusCode;
use common::TestApp;
use sqlx::PgPool;

const PW: &str = "correct horse battery staple";

/// Health says it is up and nothing else; the version is for signed-in users.
#[sqlx::test(migrator = "db::MIGRATOR")]
async fn health_says_only_ok_and_me_reports_version(pool: PgPool) {
    let app = TestApp::new(pool);
    let (status, body) = app.get("/api/v1/health").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, serde_json::json!({ "status": "ok" }));

    app.create_user("a@example.com", PW, model::Role::ReadOnly)
        .await;
    let s = app.login("a@example.com", PW).await;
    let me = app
        .send(axum::http::Method::GET, "/api/v1/me", None, &s)
        .await
        .json();
    assert_eq!(me["version"], release::VERSION);
    assert_eq!(me["build_id"], release::BUILD_ID);
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn ready_when_migrated(pool: PgPool) {
    let app = TestApp::new(pool);
    let (status, body) = app.get("/api/v1/ready").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "ready");
}

#[sqlx::test(migrations = false)]
async fn not_ready_without_migrations(pool: PgPool) {
    let app = TestApp::new(pool);
    let (status, body) = app.get("/api/v1/ready").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["code"], "schema_mismatch");
}

#[sqlx::test(migrations = false)]
async fn unknown_api_path_is_problem_json(pool: PgPool) {
    let app = TestApp::new(pool);
    let res = app
        .request(axum::http::Method::GET, "/api/v1/nope", None, &[])
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.content_type(), "application/problem+json");
    assert_eq!(res.json()["code"], "not_found");
}

#[test]
fn openapi_version_comes_from_release() {
    let doc = api::openapi();
    assert_eq!(doc.info.version, release::VERSION);
    assert!(doc.paths.paths.contains_key("/api/v1/health"));
    assert!(doc.paths.paths.contains_key("/api/v1/ready"));
}
