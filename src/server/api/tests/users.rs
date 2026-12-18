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
const USERS: &str = "/api/v1/users";

async fn admin(app: &TestApp) -> (model::User, Session) {
    let user = app
        .create_named_user("ada@example.com", PW, model::Role::Admin, "Ada", "Lovelace")
        .await;
    let s = app.login("ada@example.com", PW).await;
    (user, s)
}

async fn create(app: &TestApp, s: &Session, body: Value) -> common::TestResponse {
    app.send(Method::POST, USERS, Some(body), s).await
}

fn grace() -> Value {
    json!({
        "email": "Grace@Example.com",
        "first_name": "Grace",
        "last_name": "Hopper",
        "role": "read_only",
        "password": "a long enough password",
    })
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn only_admins_manage_users(pool: PgPool) {
    let app = TestApp::new(pool);
    let (ada, _) = admin(&app).await;
    app.create_user("m@example.com", PW, model::Role::ReadOnly)
        .await;
    let m = app.login("m@example.com", PW).await;

    assert_eq!(
        app.send(Method::GET, USERS, None, &m).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        create(&app, &m, grace()).await.status,
        StatusCode::FORBIDDEN
    );
    let one = format!("{USERS}/{}", ada.id);
    let res = app
        .send(Method::PATCH, &one, Some(json!({ "first_name": "X" })), &m)
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(
        app.send(Method::DELETE, &one, None, &m).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.request(Method::GET, USERS, None, &[]).await.status,
        StatusCode::UNAUTHORIZED
    );
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn create_list_and_sign_in(pool: PgPool) {
    let app = TestApp::new(pool);
    let (ada, s) = admin(&app).await;

    let res = create(&app, &s, grace()).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    let created = res.json();
    assert_eq!(created["email"], "grace@example.com");
    assert_eq!(created["role"], "read_only");
    assert!(created["last_login_at"].is_null());
    assert!((100_000_000..1_000_000_000).contains(&created["short_id"].as_i64().unwrap()));
    let id = created["id"].as_str().unwrap().to_owned();
    assert_eq!(res.headers["location"], format!("{USERS}/{id}"));

    // Listed by last name; Ada has signed in, Grace not yet.
    let list = app.send(Method::GET, USERS, None, &s).await.json();
    let names: Vec<_> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u["last_name"].clone())
        .collect();
    assert_eq!(names, ["Hopper", "Lovelace"]);
    assert!(list[1]["last_login_at"].is_string());
    assert!(list[0]["last_login_at"].is_null());

    // The new user signs in with the password they were given.
    let g = app
        .login("grace@example.com", "a long enough password")
        .await;
    let me = app.send(Method::GET, "/api/v1/me", None, &g).await.json();
    assert!(me["user"]["last_login_at"].is_string());

    let audit = db::audit::for_resource(&app.pool, "user", uuid::Uuid::parse_str(&id).unwrap())
        .await
        .unwrap();
    assert_eq!(audit[0].action, "user.create");
    assert_eq!(audit[0].actor_id, Some(ada.id));
    assert_eq!(audit[0].detail["email"], "grace@example.com");
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn create_refuses_bad_input(pool: PgPool) {
    let app = TestApp::new(pool);
    let (_, s) = admin(&app).await;

    let mut taken = grace();
    taken["email"] = json!("ADA@example.com");
    let res = create(&app, &s, taken).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.json()["code"], "email_taken");

    for (field, value) in [
        ("password", json!("too short")),
        ("email", json!("not an address")),
        ("first_name", json!("  ")),
    ] {
        let mut body = grace();
        body[field] = value;
        let res = create(&app, &s, body).await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{field}");
    }
    assert_eq!(
        app.send(Method::GET, USERS, None, &s)
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn update_changes_and_protects_your_own_role(pool: PgPool) {
    let app = TestApp::new(pool);
    let (ada, s) = admin(&app).await;
    let id = create(&app, &s, grace()).await.json()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let url = format!("{USERS}/{id}");

    let res = app
        .send(
            Method::PATCH,
            &url,
            Some(json!({ "last_name": "Murray Hopper", "role": "admin" })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    assert_eq!(res.json()["last_name"], "Murray Hopper");
    assert_eq!(res.json()["role"], "admin");
    assert_eq!(res.json()["first_name"], "Grace");

    let res = app
        .send(
            Method::PATCH,
            &url,
            Some(json!({ "email": "ada@example.com" })),
            &s,
        )
        .await;
    assert_eq!(res.json()["code"], "email_taken");

    let mine = format!("{USERS}/{}", ada.id);
    let res = app
        .send(
            Method::PATCH,
            &mine,
            Some(json!({ "role": "read_only" })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.json()["code"], "own_role");
    // Your own name is fine.
    let res = app
        .send(
            Method::PATCH,
            &mine,
            Some(json!({ "first_name": "Augusta Ada" })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);

    let audit = db::audit::for_resource(&app.pool, "user", uuid::Uuid::parse_str(&id).unwrap())
        .await
        .unwrap();
    let update = audit.iter().find(|r| r.action == "user.update").unwrap();
    assert_eq!(
        update.detail["role"],
        json!({ "from": { "role": "read_only" }, "to": { "role": "admin" } })
    );
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn delete_signs_out_and_frees_the_address(pool: PgPool) {
    let app = TestApp::new(pool);
    let (ada, s) = admin(&app).await;
    let id = create(&app, &s, grace()).await.json()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let g = app
        .login("grace@example.com", "a long enough password")
        .await;
    let url = format!("{USERS}/{id}");

    assert_eq!(
        app.send(Method::DELETE, &url, None, &s).await.status,
        StatusCode::NO_CONTENT
    );
    // Signed out everywhere, and cannot sign in again.
    assert_eq!(
        app.send(Method::GET, "/api/v1/me", None, &g).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.try_login("grace@example.com", "a long enough password")
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.send(Method::GET, USERS, None, &s)
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        app.send(Method::DELETE, &url, None, &s).await.status,
        StatusCode::NOT_FOUND
    );

    let audit = db::audit::for_resource(&app.pool, "user", uuid::Uuid::parse_str(&id).unwrap())
        .await
        .unwrap();
    let delete = audit.iter().find(|r| r.action == "user.delete").unwrap();
    assert_eq!(delete.detail["sessions_ended"], 1);

    // The address can be given to a new user.
    assert_eq!(create(&app, &s, grace()).await.status, StatusCode::CREATED);

    let mine = format!("{USERS}/{}", ada.id);
    let res = app.send(Method::DELETE, &mine, None, &s).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.json()["code"], "own_account");
}
