// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode, header};
use common::TestApp;
use sqlx::PgPool;

const PW: &str = "correct horse battery staple";

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn login_me_logout(pool: PgPool) {
    let app = TestApp::new(pool);
    let user = app
        .create_user("admin@example.com", PW, model::Role::Admin)
        .await;

    let res = app.try_login("Admin@Example.com", PW).await;
    assert_eq!(res.status, StatusCode::OK);
    let cookie = res
        .headers
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap();
    for attr in [
        "__Host-papyrus_session=",
        "HttpOnly",
        "Secure",
        "SameSite=Lax",
    ] {
        assert!(cookie.contains(attr), "{cookie}");
    }
    assert_eq!(res.json()["user"]["email"], "admin@example.com");
    assert_eq!(res.json()["user"]["role"], "admin");

    let session = app.login("admin@example.com", PW).await;
    let me = app.send(Method::GET, "/api/v1/me", None, &session).await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.json()["user"]["id"], user.id.to_string());
    assert_eq!(me.json()["csrf_token"], session.csrf);

    let out = app
        .send(Method::POST, "/api/v1/auth/logout", None, &session)
        .await;
    assert_eq!(out.status, StatusCode::NO_CONTENT);
    let me = app.send(Method::GET, "/api/v1/me", None, &session).await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);

    let audit = sqlx::query_scalar::<_, String>(
        "select action from audit_log where actor_id = $1 order by at, id",
    )
    .bind(user.id.as_uuid())
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(audit, ["auth.login", "auth.login", "auth.logout"]);
}

/// The session cookie is `__Host-` prefixed: a valid token under the old name
/// is not a session, and signing out clears both names.
#[sqlx::test(migrator = "db::MIGRATOR")]
async fn only_the_prefixed_cookie_is_a_session(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("a@example.com", PW, model::Role::ReadOnly)
        .await;
    let session = app.login("a@example.com", PW).await;
    let (name, token) = session.cookie.split_once('=').unwrap();
    assert_eq!(name, "__Host-papyrus_session");

    let old = format!("papyrus_session={token}");
    let res = app
        .request(Method::GET, "/api/v1/me", None, &[("cookie", &old)])
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);

    let out = app
        .send(Method::POST, "/api/v1/auth/logout", None, &session)
        .await;
    assert_eq!(out.status, StatusCode::NO_CONTENT);
    let cleared: Vec<&str> = out
        .headers
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|v| v.to_str().unwrap())
        .collect();
    for name in ["__Host-papyrus_session=;", "papyrus_session=;"] {
        assert!(
            cleared
                .iter()
                .any(|c| c.starts_with(name) && c.contains("Max-Age=0") && c.contains("Path=/;")),
            "{name} not cleared: {cleared:?}"
        );
    }
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn me_returns_names_and_role(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app
        .create_named_user(
            "ada@example.com",
            PW,
            model::Role::Admin,
            " Ada ",
            "Lovelace",
        )
        .await;
    app.create_named_user("m@example.com", PW, model::Role::ReadOnly, "Grace", "")
        .await;

    let s = app.login("ada@example.com", PW).await;
    let me = app.send(Method::GET, "/api/v1/me", None, &s).await;
    assert_eq!(me.status, StatusCode::OK);
    let user = &me.json()["user"];
    assert_eq!(user["id"], admin.id.to_string());
    assert_eq!(user["email"], "ada@example.com");
    assert_eq!(user["first_name"], "Ada");
    assert_eq!(user["last_name"], "Lovelace");
    assert_eq!(user["role"], "admin");
    assert!(user.get("display_name").is_none());

    let s = app.login("m@example.com", PW).await;
    let user = app.send(Method::GET, "/api/v1/me", None, &s).await.json()["user"].clone();
    assert_eq!(user["first_name"], "Grace");
    assert_eq!(user["last_name"], "");
    assert_eq!(user["role"], "read_only");

    // All five are required in the OpenAPI schema, so generated clients see them
    // as non-optional.
    let doc = serde_json::to_value(api::openapi()).unwrap();
    let required = doc["components"]["schemas"]["UserView"]["required"]
        .as_array()
        .unwrap();
    for field in ["id", "email", "first_name", "last_name", "role"] {
        assert!(required.iter().any(|r| r == field), "{field} not required");
    }
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn wrong_password_is_rejected_and_audited(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("a@example.com", PW, model::Role::ReadOnly)
        .await;

    for (email, pw) in [
        ("a@example.com", "wrong password!!"),
        ("nobody@example.com", PW),
        ("not an email", PW),
    ] {
        let res = app.try_login(email, pw).await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED);
        assert_eq!(res.content_type(), "application/problem+json");
        assert_eq!(res.json()["code"], "invalid_credentials");
        assert!(res.headers.get(header::SET_COOKIE).is_none());
    }
    let failed: i64 =
        sqlx::query_scalar("select count(*) from audit_log where action = 'auth.login_failed'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(failed, 3);
}

/// Something typed into the e-mail field that is not an address may be a
/// password: it is never stored, and oversized fields are cut off early.
#[sqlx::test(migrator = "db::MIGRATOR")]
async fn failed_logins_never_store_what_is_not_an_address(pool: PgPool) {
    let app = TestApp::new(pool);
    let secret = "MyS3cretPassw0rd!";
    let res = app.try_login(secret, PW).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.json()["code"], "invalid_credentials");
    let leaked: i64 =
        sqlx::query_scalar("select count(*) from audit_log a where position($1 in a::text) > 0")
            .bind(secret)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(leaked, 0);
    let detail: serde_json::Value =
        sqlx::query_scalar("select detail from audit_log where action = 'auth.login_failed'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(
        detail,
        serde_json::json!({ "email": null, "malformed": true })
    );

    let huge = "a".repeat(100 * 1024);
    let res = app.try_login(&huge, PW).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.json()["code"], "invalid_credentials");
    let long_password = "p".repeat(authn::MAX_PASSWORD_BYTES + 1);
    let res = app.try_login("a@example.com", &long_password).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.json()["code"], "invalid_credentials");
    let sizes: Vec<i32> = sqlx::query_scalar(
        "select octet_length(a::text) from audit_log a where action = 'auth.login_failed'",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(sizes.len(), 3);
    for size in sizes {
        assert!(size < 200, "{size} bytes");
    }
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn mutating_requests_need_csrf(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("a@example.com", PW, model::Role::ReadOnly)
        .await;
    let session = app.login("a@example.com", PW).await;

    let res = app
        .request(
            Method::POST,
            "/api/v1/auth/logout",
            None,
            &[("cookie", &session.cookie)],
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(res.json()["code"], "csrf_failed");

    let res = app
        .request(
            Method::POST,
            "/api/v1/auth/logout",
            None,
            &[("cookie", &session.cookie), ("x-csrf-token", "forged")],
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    // GET needs no CSRF token.
    let res = app
        .request(
            Method::GET,
            "/api/v1/me",
            None,
            &[("cookie", &session.cookie)],
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn login_is_rate_limited(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("a@example.com", PW, model::Role::ReadOnly)
        .await;
    for _ in 0..5 {
        let res = app.try_login("a@example.com", "wrong password!!").await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    }
    // Locked out, even with the right password.
    let res = app.try_login("a@example.com", PW).await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(res.json()["code"], "rate_limited");
    assert!(res.headers.get(header::RETRY_AFTER).is_some());
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn non_json_login_is_problem_json(pool: PgPool) {
    let app = TestApp::new(pool);
    let res = app
        .request(Method::POST, "/api/v1/auth/login", None, &[])
        .await;
    assert_eq!(res.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(res.content_type(), "application/problem+json");
}

/// Every route in the OpenAPI document, other than health, ready and login,
/// answers 401 problem+json without a session.
#[sqlx::test(migrator = "db::MIGRATOR")]
async fn every_protected_route_requires_a_session(pool: PgPool) {
    let app = TestApp::new(pool);
    let doc = serde_json::to_value(api::openapi()).unwrap();
    // The second sign-in step is public too: it needs the __Secure-papyrus_mfa cookie,
    // which the tests in mfa.rs cover.
    let public = [
        "/api/v1/health",
        "/api/v1/ready",
        "/api/v1/auth/login",
        "/api/v1/auth/mfa/verify",
    ];
    let mut checked = 0;
    for (path, item) in doc["paths"].as_object().unwrap() {
        if public.contains(&path.as_str()) {
            continue;
        }
        let uri = path
            .split('/')
            .map(|seg| {
                if seg.starts_with('{') {
                    uuid::Uuid::now_v7().to_string()
                } else {
                    seg.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("/");
        for method in item.as_object().unwrap().keys() {
            let Ok(m) = method.to_uppercase().parse::<Method>() else {
                continue;
            };
            let res = app
                .request(m.clone(), &uri, Some(serde_json::json!({})), &[])
                .await;
            assert_eq!(res.status, StatusCode::UNAUTHORIZED, "{m} {uri}");
            assert_eq!(res.content_type(), "application/problem+json", "{m} {uri}");
            checked += 1;
        }
    }
    assert!(checked >= 2);
}
