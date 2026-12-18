// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::{OWN_PASSWORD, Session, TestApp};
use serde_json::{Value, json};
use sqlx::PgPool;

const PW: &str = "correct horse battery staple";
const NEW: &str = "a different long password";

async fn create(app: &TestApp, admin: &Session, email: &str, role: &str) -> String {
    let res = app
        .send(
            Method::POST,
            "/api/v1/users",
            Some(json!({ "email": email, "first_name": "N", "role": role, "password": PW })),
            admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    res.json()["id"].as_str().unwrap().to_owned()
}

async fn sessions_of(app: &TestApp, email: &str) -> i64 {
    sqlx::query_scalar(
        "select count(*) from sessions s join users u on u.id = s.user_id where u.email = $1",
    )
    .bind(email)
    .fetch_one(&app.pool)
    .await
    .unwrap()
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn changing_ones_own_password(pool: PgPool) {
    let app = TestApp::new(pool);
    let user = app
        .create_user("a@example.com", PW, model::Role::ReadOnly)
        .await;
    let here = app.login("a@example.com", PW).await;
    let _elsewhere = app.login("a@example.com", PW).await;
    let change = |body: Value| app.send(Method::POST, "/api/v1/me/password", Some(body), &here);

    let res = change(json!({ "current_password": "not it at all", "new_password": NEW })).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.json()["code"], "invalid_credentials");
    let res = change(json!({ "current_password": PW, "new_password": "short" })).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        res.json()["detail"]
            .as_str()
            .unwrap()
            .contains("new_password")
    );
    let res = change(json!({ "current_password": PW, "new_password": PW })).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(sessions_of(&app, "a@example.com").await, 2);

    let res = change(json!({ "current_password": PW, "new_password": NEW })).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.json());
    // The other session ended; this one stays.
    assert_eq!(sessions_of(&app, "a@example.com").await, 1);
    let me = app.send(Method::GET, "/api/v1/me", None, &here).await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.json()["password_change_required"], false);
    assert_eq!(
        app.try_login("a@example.com", PW).await.status,
        StatusCode::UNAUTHORIZED
    );
    app.login("a@example.com", NEW).await;
    let detail: Value = sqlx::query_scalar(
        "select detail from audit_log where action = 'user.password_changed' and resource_id = $1",
    )
    .bind(user.id.as_uuid())
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(detail["other_sessions_ended"], 1);
    assert!(!detail.to_string().contains(NEW));
}

/// A password someone else set is temporary: the new user can do nothing
/// but change it, and then sets up two-factor authentication if required.
#[sqlx::test(migrator = "db::MIGRATOR")]
async fn a_new_user_must_choose_a_password_before_anything_else(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("root@example.com", PW, model::Role::Admin)
        .await;
    let admin = app.login("root@example.com", PW).await;
    // Created first: with the requirement on, the administrator (who has no
    // second factor) could not.
    create(&app, &admin, "new@example.com", "read_only").await;
    let res = app
        .send(
            Method::PUT,
            "/api/v1/settings/security",
            Some(
                json!({ "require_mfa": true, "password_policy": { "min_length": 12,
                "require_uppercase": false, "require_lowercase": false,
                "require_digit": false, "require_symbol": false } }),
            ),
            &admin,
        )
        .await;
    assert!(res.status.is_success(), "{}", res.json());

    let res = app.try_login("new@example.com", PW).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json()["password_change_required"], true);
    let s = app.login("new@example.com", PW).await;
    for (method, path) in [
        (Method::GET, "/api/v1/organizations"),
        (Method::POST, "/api/v1/me/mfa/totp/enroll"),
        (Method::GET, "/api/v1/me/mfa"),
    ] {
        let res = app
            .send(method, path, Some(json!({ "password": PW })), &s)
            .await;
        assert_eq!(res.status, StatusCode::FORBIDDEN, "{path}");
        assert_eq!(res.json()["code"], "password_change_required", "{path}");
    }
    let me = app.send(Method::GET, "/api/v1/me", None, &s).await.json();
    assert_eq!(me["password_change_required"], true);
    let policy = app
        .send(Method::GET, "/api/v1/password-policy", None, &s)
        .await;
    assert_eq!(policy.status, StatusCode::OK);

    let res = app
        .send(
            Method::POST,
            "/api/v1/me/password",
            Some(json!({ "current_password": PW, "new_password": OWN_PASSWORD })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.json());
    // Then the second factor, as the instance requires.
    let me = app.send(Method::GET, "/api/v1/me", None, &s).await.json();
    assert_eq!(me["password_change_required"], false);
    assert_eq!(me["mfa_enrollment_required"], true);
    let res = app
        .send(Method::GET, "/api/v1/organizations", None, &s)
        .await;
    assert_eq!(res.json()["code"], "mfa_enrollment_required");
    let res = app.send(Method::GET, "/api/v1/me/mfa", None, &s).await;
    assert_eq!(res.status, StatusCode::OK);
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn an_expired_temporary_password_does_not_sign_in(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("root@example.com", PW, model::Role::Admin)
        .await;
    let admin = app.login("root@example.com", PW).await;
    create(&app, &admin, "late@example.com", "read_only").await;
    let left: f64 = sqlx::query_scalar(
        "select extract(epoch from password_expires_at - now())::float8 from users where email = $1",
    )
    .bind("late@example.com")
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert!((6.9 * 86400.0..=7.0 * 86400.0).contains(&left), "{left}");
    sqlx::query(
        "update users set password_expires_at = now() - interval '1 second' where email = $1",
    )
    .bind("late@example.com")
    .execute(&app.pool)
    .await
    .unwrap();
    let res = app.try_login("late@example.com", PW).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.json()["code"], "invalid_credentials");
}

async fn reset(app: &TestApp, id: &str, s: &Session) -> common::TestResponse {
    app.send(
        Method::POST,
        &format!("/api/v1/users/{id}/password"),
        Some(json!({ "password": NEW })),
        s,
    )
    .await
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn administrators_and_managers_reset_passwords(pool: PgPool) {
    let app = TestApp::new(pool);
    let root = app
        .create_user("root@example.com", PW, model::Role::Admin)
        .await;
    let admin = app.login("root@example.com", PW).await;
    app.create_user("m@example.com", PW, model::Role::Manager)
        .await;
    let manager = app.login("m@example.com", PW).await;
    let reader = create(&app, &admin, "r@example.com", "read_only").await;
    let reader_session = app.first_login("r@example.com", PW).await;

    // An administrator is beyond a manager.
    assert_eq!(
        reset(&app, &root.id.to_string(), &manager).await.status,
        StatusCode::FORBIDDEN
    );
    // One's own is a change, not a reset.
    let res = reset(&app, &root.id.to_string(), &admin).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.json()["code"], "own_account");
    // The policy applies.
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/users/{reader}/password"),
            Some(json!({ "password": "short" })),
            &manager,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    let res = reset(&app, &reader, &manager).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.json());
    // Signed out everywhere; the old password is gone; the new one is temporary.
    let me = app
        .send(Method::GET, "/api/v1/me", None, &reader_session)
        .await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        app.try_login("r@example.com", OWN_PASSWORD).await.status,
        StatusCode::UNAUTHORIZED
    );
    let res = app.try_login("r@example.com", NEW).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json()["password_change_required"], true);
    let detail: Value =
        sqlx::query_scalar("select detail from audit_log where action = 'user.password_reset'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(detail["sessions_ended"], 1);
    assert!(!detail.to_string().contains(NEW));

    // Read-only users reset nobody.
    let s = app.login("r@example.com", NEW).await;
    let _ = app
        .send(
            Method::POST,
            "/api/v1/me/password",
            Some(json!({ "current_password": NEW, "new_password": OWN_PASSWORD })),
            &s,
        )
        .await;
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/users/{}/password", root.id),
            Some(json!({ "password": NEW })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
}
