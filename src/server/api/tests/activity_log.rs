// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Admin's Activity Logs: everything everyone did, filtered, a page at a
//! time, and only the organizations the reader may access.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::{Session, TestApp};
use serde_json::{Value, json};
use sqlx::PgPool;

const PW: &str = "correct horse battery staple";

async fn post(app: &TestApp, s: &Session, uri: &str, body: Value) -> Value {
    let res = app.send(Method::POST, uri, Some(body), s).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    res.json()
}

fn actions(page: &Value) -> Vec<&str> {
    page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["action"].as_str().unwrap())
        .collect()
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn the_log_lists_everything_by_filter_and_access(pool: PgPool) {
    let app = TestApp::new(pool);
    let ada = app
        .create_named_user("root@example.com", PW, model::Role::Admin, "Ada", "Root")
        .await;
    let admin = app.login("root@example.com", PW).await;
    let acme = post(
        &app,
        &admin,
        "/api/v1/organizations",
        json!({ "name": "Acme" }),
    )
    .await;
    let acme_id = acme["id"].as_str().unwrap().to_owned();
    let globex = post(
        &app,
        &admin,
        "/api/v1/organizations",
        json!({ "name": "Globex" }),
    )
    .await;
    let globex_id = globex["id"].as_str().unwrap().to_owned();
    post(
        &app,
        &admin,
        &format!("/api/v1/organizations/{acme_id}/passwords"),
        json!({ "name": "Router", "password": "secret-value" }),
    )
    .await;

    // A custom role that reads the log, in Acme only.
    let role = post(
        &app,
        &admin,
        "/api/v1/roles",
        json!({ "name": "Auditor", "permissions": ["activity_logs.view"] }),
    )
    .await;
    post(
        &app,
        &admin,
        "/api/v1/users",
        json!({ "email": "audit@example.com", "first_name": "Al", "role": "custom",
                "custom_role_id": role["id"], "password": PW,
                "all_organizations": false, "organization_ids": [acme_id] }),
    )
    .await;
    let auditor = app.first_login("audit@example.com", PW).await;

    // Everything, newest first, with names.
    let (status, page) = app.get_as("/api/v1/admin/activity-log", &admin).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    let all = actions(&page);
    assert!(all.contains(&"auth.login"), "{all:?}");
    assert!(all.contains(&"organization.create"));
    assert!(all.contains(&"role.create"));
    let created = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["action"] == "password.create")
        .unwrap();
    assert_eq!(created["actor_name"], "Ada Root");
    assert_eq!(created["resource_name"], "Router");
    assert_eq!(created["organization"]["name"], "Acme");
    assert_eq!(page["total"].as_i64().unwrap(), all.len() as i64);

    // Filters: by kind, organization and user, and a page at a time.
    let (_, page) = app
        .get_as("/api/v1/admin/activity-log?category=password", &admin)
        .await;
    assert_eq!(actions(&page), ["password.create"]);
    let (_, page) = app
        .get_as(
            &format!("/api/v1/admin/activity-log?organization_id={globex_id}"),
            &admin,
        )
        .await;
    assert_eq!(actions(&page), ["organization.create"]);
    let (_, page) = app
        .get_as(
            &format!(
                "/api/v1/admin/activity-log?user_id={}&per_page=2&page=2",
                ada.id
            ),
            &admin,
        )
        .await;
    assert_eq!(page["items"].as_array().unwrap().len(), 2);
    assert!(page["total"].as_i64().unwrap() > 4);
    let (_, kinds) = app
        .get_as("/api/v1/admin/activity-log/categories", &admin)
        .await;
    let kinds: Vec<&str> = kinds
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k.as_str().unwrap())
        .collect();
    assert!(
        kinds.contains(&"auth") && kinds.contains(&"password"),
        "{kinds:?}"
    );

    // The auditor sees Acme and what is outside any organization, not Globex.
    let (status, page) = app.get_as("/api/v1/admin/activity-log", &auditor).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    let orgs: Vec<&str> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["organization"]["name"].as_str())
        .collect();
    assert!(orgs.contains(&"Acme"));
    assert!(!orgs.contains(&"Globex"));
    assert!(actions(&page).contains(&"user.create"));

    // Without the permission, nothing; bad paging is refused.
    post(
        &app,
        &admin,
        "/api/v1/users",
        json!({ "email": "ro@example.com", "first_name": "Ro", "role": "read_only",
                "password": PW }),
    )
    .await;
    let reader = app.first_login("ro@example.com", PW).await;
    let (status, _) = app.get_as("/api/v1/admin/activity-log", &reader).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = app
        .get_as("/api/v1/admin/activity-log?per_page=0", &admin)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
