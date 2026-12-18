// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::{Session, TestApp};
use serde_json::{Value, json};
use sqlx::PgPool;

const PW: &str = "correct horse battery staple";

/// An administrator, and a user whose custom role has only `users.manage`.
async fn setup(app: &TestApp) -> (Session, String, Session) {
    app.create_user("ada@example.com", PW, model::Role::Admin)
        .await;
    let admin = app.login("ada@example.com", PW).await;
    let res = app
        .send(
            Method::POST,
            "/api/v1/roles",
            Some(json!({ "name": "Help desk", "permissions": ["users.manage"] })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    let role_id = res.json()["id"].as_str().unwrap().to_owned();
    let res = create(app, &admin, "desk@example.com", "custom", Some(&role_id)).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    let desk = app.first_login("desk@example.com", PW).await;
    (admin, role_id, desk)
}

async fn create(
    app: &TestApp,
    s: &Session,
    email: &str,
    role: &str,
    custom: Option<&str>,
) -> common::TestResponse {
    app.send(
        Method::POST,
        "/api/v1/users",
        Some(json!({
            "email": email, "first_name": "New", "role": role,
            "custom_role_id": custom, "password": PW,
        })),
        s,
    )
    .await
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn nobody_gives_a_role_with_more_than_they_have(pool: PgPool) {
    let app = TestApp::new(pool);
    let (_admin, role_id, desk) = setup(&app).await;

    for role in ["manager", "editor", "creator"] {
        let res = create(&app, &desk, &format!("{role}@example.com"), role, None).await;
        assert_eq!(res.status, StatusCode::FORBIDDEN, "{role}");
    }
    let res = create(&app, &desk, "ro@example.com", "read_only", None).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    let res = create(&app, &desk, "peer@example.com", "custom", Some(&role_id)).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());

    // Nor by raising someone it may change.
    let ro = res_id(&create(&app, &desk, "ro2@example.com", "read_only", None).await);
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/users/{ro}"),
            Some(json!({ "role": "manager" })),
            &desk,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    // Nothing was created or changed by the refused requests.
    assert!(find(&app, &desk, "manager@example.com").await.is_none());
    let ro2 = find(&app, &desk, "ro2@example.com").await.unwrap();
    assert_eq!(ro2["role"], "read_only");
}

/// The active user with this address, as `GET /users` lists them.
async fn find(app: &TestApp, s: &Session, email: &str) -> Option<Value> {
    let res = app.send(Method::GET, "/api/v1/users", None, s).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    res.json()
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["email"] == email)
        .cloned()
}

fn res_id(res: &common::TestResponse) -> String {
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    res.json()["id"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn nobody_acts_on_a_user_with_more_than_they_have(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, _role_id, desk) = setup(&app).await;
    let manager = res_id(&create(&app, &admin, "m@example.com", "manager", None).await);

    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/users/{manager}"),
            Some(json!({ "first_name": "Renamed" })),
            &desk,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN, "update");
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/users/{manager}/password"),
            Some(json!({ "password": "a temporary password" })),
            &desk,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN, "password reset");
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/users/{manager}/mfa/reset"),
            None,
            &desk,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN, "mfa reset");
    let res = app
        .send(
            Method::DELETE,
            &format!("/api/v1/users/{manager}"),
            None,
            &desk,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN, "delete");
    // The manager is still there, unchanged, and still signs in.
    let m = find(&app, &admin, "m@example.com").await.unwrap();
    assert_eq!(m["first_name"], "New");
    app.first_login("m@example.com", PW).await;
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn a_manager_still_creates_and_manages_managers(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, _role_id, _desk) = setup(&app).await;
    res_id(&create(&app, &admin, "m@example.com", "manager", None).await);
    let m = app.first_login("m@example.com", PW).await;

    let other = res_id(&create(&app, &m, "m2@example.com", "manager", None).await);
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/users/{other}"),
            Some(json!({ "role": "editor" })),
            &m,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    let res = app
        .send(Method::DELETE, &format!("/api/v1/users/{other}"), None, &m)
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    // But not an administrator, as before.
    let res = create(&app, &m, "boss@example.com", "admin", None).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn deleting_a_custom_role_moves_its_users_to_the_replacement(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, role_id, desk) = setup(&app).await;
    // Only an administrator manages roles, so the replacement needs no check.
    let res = app
        .send(
            Method::DELETE,
            &format!("/api/v1/roles/{role_id}?replacement=manager"),
            None,
            &desk,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = app
        .send(
            Method::DELETE,
            &format!("/api/v1/roles/{role_id}?replacement=manager"),
            None,
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let me: Value = app
        .send(Method::GET, "/api/v1/me", None, &desk)
        .await
        .json();
    assert_eq!(me["user"]["role"], "manager");
}
