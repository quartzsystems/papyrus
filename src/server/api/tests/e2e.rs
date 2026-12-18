// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! End to end: log in, then create, list, read, update and archive an
//! organization, checking authorization and the audit trail.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode, header};
use common::TestApp;
use serde_json::json;
use sqlx::PgPool;

const PW: &str = "correct horse battery staple";

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn login_and_organization_crud(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app
        .create_user("admin@example.com", PW, model::Role::Admin)
        .await;
    let s = app.login("admin@example.com", PW).await;

    // Create.
    let res = app
        .send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({ "name": " Acme Corp ", "short_name": "ACME" })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    let org = res.json();
    let id = org["id"].as_str().unwrap().to_owned();
    assert_eq!(org["name"], "Acme Corp");
    assert_eq!(org["archived_at"], serde_json::Value::Null);
    assert_eq!(
        res.headers.get(header::LOCATION).unwrap().to_str().unwrap(),
        format!("/api/v1/organizations/{id}")
    );

    // Read and list.
    let res = app
        .send(
            Method::GET,
            &format!("/api/v1/organizations/{id}"),
            None,
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json()["short_name"], "ACME");
    let res = app
        .send(Method::GET, "/api/v1/organizations", None, &s)
        .await;
    assert_eq!(res.json()["items"].as_array().unwrap().len(), 1);
    assert_eq!(res.json()["next_cursor"], serde_json::Value::Null);

    // Update: rename, then clear the short name.
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/organizations/{id}"),
            Some(json!({ "name": "Acme Ltd" })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    assert_eq!(res.json()["name"], "Acme Ltd");
    assert_eq!(res.json()["short_name"], "ACME");
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/organizations/{id}"),
            Some(json!({ "short_name": null })),
            &s,
        )
        .await;
    assert_eq!(res.json()["short_name"], serde_json::Value::Null);

    // Archive; then it is hidden from the default list, read-only, and cannot be archived again.
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/organizations/{id}/archive"),
            None,
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert!(res.json()["archived_at"].is_string());
    let res = app
        .send(Method::GET, "/api/v1/organizations", None, &s)
        .await;
    assert!(res.json()["items"].as_array().unwrap().is_empty());
    let res = app
        .send(
            Method::GET,
            "/api/v1/organizations?include_archived=true",
            None,
            &s,
        )
        .await;
    assert_eq!(res.json()["items"].as_array().unwrap().len(), 1);
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/organizations/{id}"),
            Some(json!({ "name": "x" })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.json()["code"], "archived");
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/organizations/{id}/archive"),
            None,
            &s,
        )
        .await;
    assert_eq!(res.json()["code"], "already_archived");

    // Every mutation has exactly one audit row, by the admin, scoped to the organization.
    let rows = db::audit::for_resource(&app.pool, "organization", id.parse().unwrap())
        .await
        .unwrap();
    let actions: Vec<_> = rows.iter().map(|r| r.action.as_str()).collect();
    assert_eq!(
        actions,
        [
            "organization.create",
            "organization.update",
            "organization.update",
            "organization.archive"
        ]
    );
    for r in &rows {
        assert_eq!(r.actor_id, Some(admin.id));
        assert_eq!(r.organization_id.map(|o| o.to_string()), Some(id.clone()));
    }
    assert_eq!(rows[1].detail["name"]["from"], "Acme Corp");
    assert_eq!(rows[1].detail["name"]["to"], "Acme Ltd");
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn members_can_read_but_not_write(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("admin@example.com", PW, model::Role::Admin)
        .await;
    app.create_user("member@example.com", PW, model::Role::ReadOnly)
        .await;
    let admin = app.login("admin@example.com", PW).await;
    let member = app.login("member@example.com", PW).await;

    let res = app
        .send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({ "name": "Acme" })),
            &admin,
        )
        .await;
    let id = res.json()["id"].as_str().unwrap().to_owned();

    let res = app
        .send(
            Method::GET,
            &format!("/api/v1/organizations/{id}"),
            None,
            &member,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    for (method, uri, body) in [
        (
            Method::POST,
            "/api/v1/organizations".to_owned(),
            Some(json!({ "name": "Nope" })),
        ),
        (
            Method::PATCH,
            format!("/api/v1/organizations/{id}"),
            Some(json!({ "name": "Nope" })),
        ),
        (
            Method::POST,
            format!("/api/v1/organizations/{id}/archive"),
            None,
        ),
    ] {
        let res = app.send(method.clone(), &uri, body, &member).await;
        assert_eq!(res.status, StatusCode::FORBIDDEN, "{method} {uri}");
        assert_eq!(res.json()["code"], "forbidden");
    }
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn validation_pagination_and_not_found(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("admin@example.com", PW, model::Role::Admin)
        .await;
    let s = app.login("admin@example.com", PW).await;

    let res = app
        .send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({ "name": "   " })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.json()["code"], "validation_failed");
    let res = app
        .send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({ "nam": "typo" })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    for i in 0..5 {
        app.send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({ "name": format!("Org {i}") })),
            &s,
        )
        .await;
    }
    let mut seen = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let uri = match &cursor {
            Some(c) => format!("/api/v1/organizations?limit=2&cursor={c}"),
            None => "/api/v1/organizations?limit=2".to_owned(),
        };
        let page = app.send(Method::GET, &uri, None, &s).await.json();
        for item in page["items"].as_array().unwrap() {
            seen.push(item["name"].as_str().unwrap().to_owned());
        }
        match page["next_cursor"].as_str() {
            Some(c) => cursor = Some(c.to_owned()),
            None => break,
        }
    }
    assert_eq!(seen, ["Org 0", "Org 1", "Org 2", "Org 3", "Org 4"]);

    let res = app
        .send(Method::GET, "/api/v1/organizations?limit=0", None, &s)
        .await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    let res = app
        .send(
            Method::GET,
            "/api/v1/organizations?cursor=garbage",
            None,
            &s,
        )
        .await;
    assert_eq!(res.json()["code"], "invalid_cursor");
    let missing = uuid::Uuid::now_v7();
    let res = app
        .send(
            Method::GET,
            &format!("/api/v1/organizations/{missing}"),
            None,
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.content_type(), "application/problem+json");
}
