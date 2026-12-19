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
    // Locked out from this address, even with the right password.
    let res = app.try_login("a@example.com", PW).await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(res.json()["code"], "rate_limited");
    assert!(res.headers.get(header::RETRY_AFTER).is_some());
}

/// Guesses sent at once are counted before any is checked: no more get
/// through than the limit allows.
#[sqlx::test(migrator = "db::MIGRATOR")]
async fn concurrent_guesses_are_counted_before_hashing(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("a@example.com", PW, model::Role::ReadOnly)
        .await;
    let tasks: Vec<_> = (0..25)
        .map(|_| {
            let router = app.router.clone();
            tokio::spawn(async move {
                use tower::ServiceExt;
                let req = axum::http::Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/auth/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(axum::body::Body::from(
                        serde_json::json!({ "email": "a@example.com", "password": "wrong password!!" })
                            .to_string(),
                    ))
                    .unwrap();
                router.oneshot(req).await.unwrap().status()
            })
        })
        .collect();
    let mut statuses = Vec::new();
    for t in tasks {
        statuses.push(t.await.unwrap());
    }
    let wrong = statuses
        .iter()
        .filter(|s| **s == StatusCode::UNAUTHORIZED)
        .count();
    let limited = statuses
        .iter()
        .filter(|s| **s == StatusCode::TOO_MANY_REQUESTS)
        .count();
    assert!(wrong <= 5, "{statuses:?}");
    assert_eq!(wrong + limited, 25, "{statuses:?}");
}

/// Behind the local proxy each client has its own count: one address
/// guessing does not lock the account for another, and the audit log and
/// session name the real clients.
#[sqlx::test(migrator = "db::MIGRATOR")]
async fn limits_and_records_follow_the_forwarded_client(pool: PgPool) {
    let app = TestApp::new(pool);
    let user = app
        .create_user("a@example.com", PW, model::Role::ReadOnly)
        .await;
    let proxy = "127.0.0.1";
    let (a, b) = ("203.0.113.10", "198.51.100.20");
    let mut statuses = Vec::new();
    for _ in 0..30 {
        statuses.push(
            app.login_from(proxy, Some(a), "a@example.com", "wrong password!!")
                .await
                .status,
        );
    }
    assert_eq!(
        statuses
            .iter()
            .filter(|s| **s == StatusCode::UNAUTHORIZED)
            .count(),
        5,
        "{statuses:?}"
    );
    assert!(
        app.login_from(proxy, Some(a), "a@example.com", PW)
            .await
            .status
            == StatusCode::TOO_MANY_REQUESTS
    );
    // A exhausts its own address limit on other accounts too.
    for n in 0..30 {
        let _ = app
            .login_from(proxy, Some(a), &format!("u{n}@example.com"), "nope nope")
            .await;
    }
    assert_eq!(
        app.login_from(proxy, Some(a), "fresh@example.com", "nope nope")
            .await
            .status,
        StatusCode::TOO_MANY_REQUESTS
    );

    // B signs in, unaffected.
    let res = app.login_from(proxy, Some(b), "a@example.com", PW).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());

    let failed_from: Vec<String> = sqlx::query_scalar(
        "select distinct host(ip) from audit_log where action = 'auth.login_failed'",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(failed_from, [a]);
    let session_ip: String = sqlx::query_scalar("select host(ip) from sessions where user_id = $1")
        .bind(user.id.as_uuid())
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(session_ip, b);
}

/// From a peer that is not a trusted proxy, `X-Forwarded-For` is ignored:
/// the guesses count against the peer, not against the address it names.
#[sqlx::test(migrator = "db::MIGRATOR")]
async fn forged_forwarded_for_is_ignored(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("a@example.com", PW, model::Role::ReadOnly)
        .await;
    let (attacker, victim) = ("203.0.113.66", "198.51.100.7");
    for _ in 0..5 {
        let res = app
            .login_from(attacker, Some(victim), "a@example.com", "wrong password!!")
            .await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    }
    let res = app
        .login_from(attacker, Some(victim), "a@example.com", PW)
        .await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS);
    // The address the header named was never counted.
    let res = app
        .login_from("127.0.0.1", Some(victim), "a@example.com", PW)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    let recorded: Vec<String> = sqlx::query_scalar(
        "select distinct host(ip) from audit_log where action = 'auth.login_failed'",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(recorded, [attacker]);
}

/// With no hashing slot free for two seconds, a sign-in is told to come back.
#[sqlx::test(migrator = "db::MIGRATOR")]
async fn hashing_waits_at_most_two_seconds(pool: PgPool) {
    let app = TestApp::with_state(pool, |mut s| {
        s.hashing = std::sync::Arc::new(tokio::sync::Semaphore::new(0));
        s
    });
    let started = std::time::Instant::now();
    let res = app.try_login("a@example.com", PW).await;
    assert_eq!(res.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(res.json()["code"], "busy");
    assert_eq!(res.headers[header::RETRY_AFTER], "1");
    let waited = started.elapsed();
    assert!(
        waited >= std::time::Duration::from_secs(2) && waited < std::time::Duration::from_secs(10),
        "{waited:?}"
    );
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
    // which the tests in mfa.rs cover. The instance's look and logo are public so
    // the sign-in page can show them; branding_email.rs covers them.
    let public = [
        "/api/v1/health",
        "/api/v1/ready",
        "/api/v1/auth/login",
        "/api/v1/auth/mfa/verify",
        "/api/v1/branding",
        "/api/v1/branding/logo",
        // Resetting a forgotten password; password_reset.rs covers them.
        "/api/v1/auth/password-reset",
        "/api/v1/auth/password-reset/check",
        "/api/v1/auth/password-reset/complete",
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
