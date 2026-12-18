// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Two-factor sign-in, enrollment, recovery codes, the administrator reset and
//! the instance policy. Codes are generated from the secret the API returns.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode, header};
use common::{Session, TestApp, TestResponse};
use serde_json::{Value, json};
use sqlx::PgPool;

const PW: &str = "correct horse battery staple";

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn code(secret: &str) -> String {
    let s = authn::totp::Secret::from_base32(secret).unwrap();
    authn::totp::generate(&s, now()).as_str().to_owned()
}

/// A code that is certainly wrong right now (and in the steps either side).
fn wrong_code(secret: &str) -> String {
    let s = authn::totp::Secret::from_base32(secret).unwrap();
    let t = now();
    let taken: Vec<String> = [t - 30, t, t + 30]
        .iter()
        .map(|t| authn::totp::generate(&s, *t).as_str().to_owned())
        .collect();
    (0..1_000_000)
        .map(|n| format!("{n:06}"))
        .find(|c| !taken.contains(c))
        .unwrap()
}

/// Lets the next code be accepted again in this test, as if 30 seconds had
/// passed.
async fn rewind(app: &TestApp, user: &model::User) {
    sqlx::query("update user_totp set last_used_step = last_used_step - 10 where user_id = $1")
        .bind(user.id.as_uuid())
        .execute(&app.pool)
        .await
        .unwrap();
}

struct Enabled {
    secret: String,
    recovery_codes: Vec<String>,
}

/// Sets up and confirms TOTP for the signed-in user.
async fn enable(app: &TestApp, s: &Session, user: &model::User) -> Enabled {
    let res = app
        .send(
            Method::POST,
            "/api/v1/me/mfa/totp/enroll",
            Some(json!({ "password": PW })),
            s,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    let secret = res.json()["secret"].as_str().unwrap().to_owned();
    let res = app
        .send(
            Method::POST,
            "/api/v1/me/mfa/totp/confirm",
            Some(json!({ "code": code(&secret) })),
            s,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    let recovery_codes = res.json()["recovery_codes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_owned())
        .collect();
    rewind(app, user).await;
    Enabled {
        secret,
        recovery_codes,
    }
}

fn set_cookies(res: &TestResponse) -> Vec<String> {
    res.headers
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|v| v.to_str().unwrap().to_owned())
        .collect()
}

/// The password step of a sign-in with MFA: the `__Secure-papyrus_mfa` cookie.
async fn start_login(app: &TestApp, email: &str) -> String {
    let res = app.try_login(email, PW).await;
    assert_eq!(res.status, StatusCode::ACCEPTED, "{}", res.json());
    let cookies = set_cookies(&res);
    assert_eq!(cookies.len(), 1, "{cookies:?}");
    assert!(
        cookies[0].starts_with("__Secure-papyrus_mfa="),
        "{cookies:?}"
    );
    cookies[0].split(';').next().unwrap().to_owned()
}

async fn verify(app: &TestApp, mfa_cookie: &str, body: Value) -> TestResponse {
    app.request(
        Method::POST,
        "/api/v1/auth/mfa/verify",
        Some(body),
        &[("cookie", mfa_cookie)],
    )
    .await
}

/// A session from a successful verify response.
fn session_from(res: &TestResponse) -> Session {
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    let cookie = set_cookies(res)
        .into_iter()
        .find(|c| c.starts_with("__Host-papyrus_session="))
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();
    Session {
        cookie,
        csrf: res.json()["csrf_token"].as_str().unwrap().to_owned(),
    }
}

async fn audit_actions(app: &TestApp, user: &model::User) -> Vec<String> {
    sqlx::query_scalar::<_, String>(
        "select action from audit_log where actor_id = $1 order by at, id",
    )
    .bind(user.id.as_uuid())
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

async fn set_policy(app: &TestApp, admin: &Session, require_mfa: bool) {
    let res = app
        .send(
            Method::PUT,
            "/api/v1/settings/security",
            Some(json!({
                "require_mfa": require_mfa,
                "password_policy": {
                    "min_length": 12,
                    "require_uppercase": false,
                    "require_lowercase": false,
                    "require_digit": false,
                    "require_symbol": false,
                },
            })),
            admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn enroll_confirm_and_sign_in_with_a_code(pool: PgPool) {
    let app = TestApp::new(pool);
    let user = app
        .create_user("ada@example.com", PW, model::Role::Editor)
        .await;

    // Without MFA, signing in is exactly as before.
    let res = app.try_login("ada@example.com", PW).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json()["user"]["mfa_enabled"], false);
    assert_eq!(res.json()["mfa_enrollment_required"], false);
    let s = app.login("ada@example.com", PW).await;
    let other = app.login("ada@example.com", PW).await;

    let status = app.send(Method::GET, "/api/v1/me/mfa", None, &s).await;
    assert_eq!(
        status.json(),
        json!({ "totp_enabled": false, "enabled_at": null, "recovery_codes_remaining": 0, "required": false })
    );

    // Enrolling needs the password.
    let res = app
        .send(
            Method::POST,
            "/api/v1/me/mfa/totp/enroll",
            Some(json!({ "password": "wrong password!" })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.json()["code"], "invalid_credentials");
    let res = app
        .send(
            Method::POST,
            "/api/v1/me/mfa/totp/confirm",
            Some(json!({ "code": "123456" })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.json()["code"], "mfa_no_pending_enrollment");

    let res = app
        .send(
            Method::POST,
            "/api/v1/me/mfa/totp/enroll",
            Some(json!({ "password": PW })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let secret = res.json()["secret"].as_str().unwrap().to_owned();
    assert_eq!(secret.len(), 32);
    let uri = res.json()["otpauth_uri"].as_str().unwrap().to_owned();
    assert!(uri.starts_with("otpauth://totp/Papyrus:ada%40example.com?secret="));
    assert!(uri.contains(&secret));

    // A wrong code does not confirm; a right one does.
    let res = app
        .send(
            Method::POST,
            "/api/v1/me/mfa/totp/confirm",
            Some(json!({ "code": wrong_code(&secret) })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.json()["code"], "mfa_invalid_code");
    let first = code(&secret);
    let res = app
        .send(
            Method::POST,
            "/api/v1/me/mfa/totp/confirm",
            Some(json!({ "code": first })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let codes = res.json()["recovery_codes"].as_array().unwrap().clone();
    assert_eq!(codes.len(), 10);

    // The other session ended; this one goes on.
    let me = app.send(Method::GET, "/api/v1/me", None, &other).await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
    let me = app.send(Method::GET, "/api/v1/me", None, &s).await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.json()["user"]["mfa_enabled"], true);
    let status = app.send(Method::GET, "/api/v1/me/mfa", None, &s).await;
    assert_eq!(status.json()["totp_enabled"], true);
    assert_eq!(status.json()["recovery_codes_remaining"], 10);
    assert!(status.json()["enabled_at"].is_string());
    let again = app
        .send(
            Method::POST,
            "/api/v1/me/mfa/totp/enroll",
            Some(json!({ "password": PW })),
            &s,
        )
        .await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert_eq!(again.json()["code"], "mfa_already_enabled");

    // The confirming code cannot be replayed to sign in.
    let mfa = start_login(&app, "ada@example.com").await;
    let res = verify(&app, &mfa, json!({ "code": first })).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.json()["code"], "mfa_invalid_code");

    // The password alone is a challenge, not a session.
    rewind(&app, &user).await;
    let mfa = start_login(&app, "ada@example.com").await;
    let res = app
        .request(Method::GET, "/api/v1/me", None, &[("cookie", &mfa)])
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    let res = app.try_login("ada@example.com", PW).await;
    assert_eq!(
        res.json()["methods"],
        json!(["totp", "recovery_code"]),
        "{}",
        res.json()
    );
    assert_eq!(res.json()["mfa_required"], true);
    let mfa = set_cookies(&res)[0].split(';').next().unwrap().to_owned();
    for attr in [
        "HttpOnly",
        "Secure",
        "SameSite=Strict",
        "Path=/api/v1/auth/mfa",
    ] {
        assert!(set_cookies(&res)[0].contains(attr));
    }

    // Both or neither factor is a bad request.
    let both = verify(&app, &mfa, json!({ "code": "1", "recovery_code": "2" })).await;
    assert_eq!(both.status, StatusCode::BAD_REQUEST);
    let neither = verify(&app, &mfa, json!({})).await;
    assert_eq!(neither.status, StatusCode::BAD_REQUEST);

    let good = code(&secret);
    let res = verify(&app, &mfa, json!({ "code": good })).await;
    let signed_in = session_from(&res);
    assert!(
        set_cookies(&res)
            .iter()
            .any(|c| c.starts_with("__Secure-papyrus_mfa=;") && c.contains("Max-Age=0"))
    );
    let me = app.send(Method::GET, "/api/v1/me", None, &signed_in).await;
    assert_eq!(me.status, StatusCode::OK);
    assert!(
        sqlx::query_scalar::<_, Option<model::OffsetDateTime>>(
            "select last_login_at from users where id = $1"
        )
        .bind(user.id.as_uuid())
        .fetch_one(&app.pool)
        .await
        .unwrap()
        .is_some()
    );

    // The same code in a new challenge is a replay; the used challenge is gone.
    let res = verify(&app, &mfa, json!({ "code": good })).await;
    assert_eq!(res.json()["code"], "mfa_challenge_expired");
    let mfa = start_login(&app, "ada@example.com").await;
    let res = verify(&app, &mfa, json!({ "code": good })).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.json()["code"], "mfa_invalid_code");

    let actions = audit_actions(&app, &user).await;
    for expected in [
        "mfa.totp_enroll_started",
        "mfa.totp_enabled",
        "auth.mfa_challenge",
        "auth.mfa_failed",
    ] {
        assert!(actions.iter().any(|a| a == expected), "{actions:?}");
    }
    let mfa_login: Value = sqlx::query_scalar(
        "select detail from audit_log where actor_id = $1 and action = 'auth.login' order by at desc limit 1",
    )
    .bind(user.id.as_uuid())
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(mfa_login, json!({ "mfa": "totp" }));

    // Nothing secret is stored or shown in the clear.
    let audit: Vec<String> = sqlx::query_scalar("select detail::text from audit_log")
        .fetch_all(&app.pool)
        .await
        .unwrap();
    let sealed: Vec<u8> = sqlx::query_scalar("select secret_sealed from user_totp")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let raw = authn::totp::Secret::from_base32(&secret).unwrap();
    assert!(
        !sealed
            .windows(raw.as_bytes().len())
            .any(|w| w == raw.as_bytes())
    );
    let users = app.send(Method::GET, "/api/v1/me", None, &signed_in).await;
    let status = app
        .send(Method::GET, "/api/v1/me/mfa", None, &signed_in)
        .await;
    let bodies = [
        String::from_utf8(users.body).unwrap(),
        String::from_utf8(status.body).unwrap(),
    ];
    for text in audit.iter().chain(bodies.iter()) {
        assert!(!text.contains(&secret), "{text}");
        assert!(!text.contains(&good), "{text}");
        assert!(!text.contains(&first), "{text}");
        for c in &codes {
            assert!(!text.contains(c.as_str().unwrap()), "{text}");
        }
    }
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn recovery_codes_work_once(pool: PgPool) {
    let app = TestApp::new(pool);
    let user = app
        .create_user("rc@example.com", PW, model::Role::ReadOnly)
        .await;
    let s = app.login("rc@example.com", PW).await;
    let enabled = enable(&app, &s, &user).await;
    let recovery = enabled.recovery_codes[0].clone();
    let codes: Vec<_> = enabled.recovery_codes.iter().collect();
    assert_eq!(codes.len(), 10);
    assert!(
        recovery.len() == 19 && recovery.chars().filter(|c| *c == '-').count() == 3,
        "{recovery}"
    );

    // Typed carelessly, it still works.
    let mfa = start_login(&app, "rc@example.com").await;
    let typed = recovery.to_lowercase().replace('-', " ");
    let res = verify(&app, &mfa, json!({ "recovery_code": typed })).await;
    let signed_in = session_from(&res);
    let status = app
        .send(Method::GET, "/api/v1/me/mfa", None, &signed_in)
        .await;
    assert_eq!(status.json()["recovery_codes_remaining"], 9);
    let actions = audit_actions(&app, &user).await;
    assert!(actions.contains(&"mfa.recovery_code_used".to_owned()));
    let detail: Value = sqlx::query_scalar(
        "select detail from audit_log where actor_id = $1 and action = 'auth.login' order by at desc limit 1",
    )
    .bind(user.id.as_uuid())
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(detail, json!({ "mfa": "recovery_code" }));

    // Never again, and the answer is the same as for a wrong TOTP code.
    let mfa = start_login(&app, "rc@example.com").await;
    let reused = verify(&app, &mfa, json!({ "recovery_code": recovery })).await;
    let wrong_totp = verify(&app, &mfa, json!({ "code": wrong_code(&enabled.secret) })).await;
    assert_eq!(reused.status, StatusCode::UNAUTHORIZED);
    assert_eq!(reused.body, wrong_totp.body);
    assert_eq!(reused.json()["code"], "mfa_invalid_code");

    // New codes need the password and a code; the old ones stop working.
    let res = app
        .send(
            Method::POST,
            "/api/v1/me/mfa/recovery-codes",
            Some(json!({ "password": PW, "code": wrong_code(&enabled.secret) })),
            &signed_in,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let res = app
        .send(
            Method::POST,
            "/api/v1/me/mfa/recovery-codes",
            Some(json!({ "password": PW, "code": enabled.recovery_codes[1] })),
            &signed_in,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    assert_eq!(res.json()["recovery_codes"].as_array().unwrap().len(), 10);
    let mfa = start_login(&app, "rc@example.com").await;
    let old = verify(
        &app,
        &mfa,
        json!({ "recovery_code": enabled.recovery_codes[2] }),
    )
    .await;
    assert_eq!(old.status, StatusCode::UNAUTHORIZED);
    let new_code = res.json()["recovery_codes"][0].as_str().unwrap().to_owned();
    let ok = verify(&app, &mfa, json!({ "recovery_code": new_code })).await;
    assert_eq!(ok.status, StatusCode::OK);
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn wrong_codes_end_the_challenge_and_lock_the_user(pool: PgPool) {
    let app = TestApp::new(pool);
    let user = app
        .create_user("lock@example.com", PW, model::Role::ReadOnly)
        .await;
    let s = app.login("lock@example.com", PW).await;
    let enabled = enable(&app, &s, &user).await;
    let wrong = wrong_code(&enabled.secret);

    // Five wrong codes end the challenge: the password is needed again.
    let mfa = start_login(&app, "lock@example.com").await;
    for _ in 0..5 {
        let res = verify(&app, &mfa, json!({ "code": wrong })).await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED);
        assert_eq!(res.json()["code"], "mfa_invalid_code");
    }
    let res = verify(&app, &mfa, json!({ "code": code(&enabled.secret) })).await;
    assert_eq!(res.json()["code"], "mfa_challenge_expired");
    let failed: i32 = sqlx::query_scalar("select failed_attempts from user_totp")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(failed, 5);
    // The failures counted against the e-mail address, as wrong passwords do.
    assert_eq!(
        app.try_login("lock@example.com", PW).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn ten_wrong_codes_in_a_row_lock_code_entry(pool: PgPool) {
    let app = TestApp::new(pool);
    let user = app
        .create_user("ten@example.com", PW, model::Role::ReadOnly)
        .await;
    let s = app.login("ten@example.com", PW).await;
    let enabled = enable(&app, &s, &user).await;

    // Nine failed earlier (in other challenges, past the address limit's window).
    sqlx::query("update user_totp set failed_attempts = 9")
        .execute(&app.pool)
        .await
        .unwrap();
    let mfa = start_login(&app, "ten@example.com").await;
    let res = verify(&app, &mfa, json!({ "code": wrong_code(&enabled.secret) })).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    // Locked: even the right code is not checked.
    let res = verify(&app, &mfa, json!({ "code": code(&enabled.secret) })).await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS);
    let retry: u64 = res.headers[header::RETRY_AFTER]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!(retry > 14 * 60 && retry <= 15 * 60, "{retry}");

    // When the lock is over, a right code works and clears the count.
    sqlx::query("update user_totp set locked_until = now() - interval '1 second'")
        .execute(&app.pool)
        .await
        .unwrap();
    let res = verify(&app, &mfa, json!({ "code": code(&enabled.secret) })).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    let failed: i32 = sqlx::query_scalar("select failed_attempts from user_totp")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(failed, 0);
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn expired_challenges_are_refused(pool: PgPool) {
    let app = TestApp::new(pool);
    let user = app
        .create_user("exp@example.com", PW, model::Role::ReadOnly)
        .await;
    let s = app.login("exp@example.com", PW).await;
    let enabled = enable(&app, &s, &user).await;
    let mfa = start_login(&app, "exp@example.com").await;
    sqlx::query("update login_challenges set expires_at = now() - interval '1 second'")
        .execute(&app.pool)
        .await
        .unwrap();
    let res = verify(&app, &mfa, json!({ "code": code(&enabled.secret) })).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.json()["code"], "mfa_challenge_expired");
    let res = verify(
        &app,
        "__Secure-papyrus_mfa=nonsense",
        json!({ "code": code(&enabled.secret) }),
    )
    .await;
    assert_eq!(res.json()["code"], "mfa_challenge_expired");
    let res = app
        .request(
            Method::POST,
            "/api/v1/auth/mfa/verify",
            Some(json!({ "code": "123456" })),
            &[],
        )
        .await;
    assert_eq!(res.json()["code"], "mfa_challenge_expired");
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn disabling_needs_password_and_code_and_the_policy_off(pool: PgPool) {
    let app = TestApp::new(pool);
    let root = app
        .create_user("root@example.com", PW, model::Role::Admin)
        .await;
    let user = app
        .create_user("dis@example.com", PW, model::Role::Editor)
        .await;
    let admin = app.login("root@example.com", PW).await;
    // With the policy on, the administrator needs MFA to turn it off again.
    enable(&app, &admin, &root).await;
    let s = app.login("dis@example.com", PW).await;
    let enabled = enable(&app, &s, &user).await;
    let disable = |password: &str, code: String| json!({ "password": password, "code": code });

    let res = app
        .send(
            Method::POST,
            "/api/v1/me/mfa/totp/disable",
            Some(disable("wrong password!", code(&enabled.secret))),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    let res = app
        .send(
            Method::POST,
            "/api/v1/me/mfa/totp/disable",
            Some(disable(PW, wrong_code(&enabled.secret))),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.json()["code"], "mfa_invalid_code");

    set_policy(&app, &admin, true).await;
    let res = app
        .send(
            Method::POST,
            "/api/v1/me/mfa/totp/disable",
            Some(disable(PW, code(&enabled.secret))),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.json()["code"], "mfa_required_by_policy");
    set_policy(&app, &admin, false).await;

    let res = app
        .send(
            Method::POST,
            "/api/v1/me/mfa/totp/disable",
            Some(disable(PW, code(&enabled.secret))),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.json());
    assert!(
        audit_actions(&app, &user)
            .await
            .contains(&"mfa.totp_disabled".to_owned())
    );
    let res = app
        .send(
            Method::POST,
            "/api/v1/me/mfa/totp/disable",
            Some(disable(PW, code(&enabled.secret))),
            &s,
        )
        .await;
    assert_eq!(res.json()["code"], "mfa_not_enabled");
    // Signing in is back to the password alone.
    assert_eq!(
        app.try_login("dis@example.com", PW).await.status,
        StatusCode::OK
    );
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn administrators_reset_other_users(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin_user = app
        .create_user("root@example.com", PW, model::Role::Admin)
        .await;
    app.create_user("boss@example.com", PW, model::Role::Manager)
        .await;
    let editor = app
        .create_user("ed@example.com", PW, model::Role::Editor)
        .await;
    let admin = app.login("root@example.com", PW).await;
    let manager = app.login("boss@example.com", PW).await;
    let ed = app.login("ed@example.com", PW).await;
    enable(&app, &ed, &editor).await;
    enable(&app, &admin, &admin_user).await;

    let users = app.send(Method::GET, "/api/v1/users", None, &admin).await;
    let mfa: Vec<(String, bool)> = users
        .json()
        .as_array()
        .unwrap()
        .iter()
        .map(|u| {
            (
                u["email"].as_str().unwrap().to_owned(),
                u["mfa_enabled"].as_bool().unwrap(),
            )
        })
        .collect();
    assert!(mfa.contains(&("ed@example.com".to_owned(), true)));
    assert!(mfa.contains(&("boss@example.com".to_owned(), false)));
    assert!(mfa.contains(&("root@example.com".to_owned(), true)));

    let reset = |id: model::UserId| format!("/api/v1/users/{id}/mfa/reset");
    // Editors cannot; managers cannot reset administrators; nobody resets their own.
    let res = app
        .send(Method::POST, &reset(admin_user.id), None, &ed)
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = app
        .send(Method::POST, &reset(admin_user.id), None, &manager)
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = app
        .send(Method::POST, &reset(admin_user.id), None, &admin)
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    let res = app
        .send(Method::POST, &reset(model::UserId::new()), None, &admin)
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    let res = app
        .send(Method::POST, &reset(editor.id), None, &manager)
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    // Signed out everywhere, and signing in needs the password only.
    let me = app.send(Method::GET, "/api/v1/me", None, &ed).await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        app.try_login("ed@example.com", PW).await.status,
        StatusCode::OK
    );
    // Again, with nothing to reset, is still fine.
    let res = app
        .send(Method::POST, &reset(editor.id), None, &manager)
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let detail: Value = sqlx::query_scalar(
        "select detail from audit_log where action = 'mfa.reset' order by at limit 1",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(detail["had_mfa"], true);
    assert_eq!(detail["email"], "ed@example.com");
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn the_policy_holds_users_until_they_enroll(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("root@example.com", PW, model::Role::Admin)
        .await;
    let user = app
        .create_user("new@example.com", PW, model::Role::Editor)
        .await;
    let admin = app.login("root@example.com", PW).await;

    // Only administrators read and change the settings.
    app.create_user("boss@example.com", PW, model::Role::Manager)
        .await;
    let manager = app.login("boss@example.com", PW).await;
    let res = app
        .send(Method::GET, "/api/v1/settings/security", None, &manager)
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = app
        .send(
            Method::PUT,
            "/api/v1/settings/security",
            Some(json!({ "require_mfa": true, "password_policy": {
                "min_length": 12, "require_uppercase": false, "require_lowercase": false,
                "require_digit": false, "require_symbol": false } })),
            &manager,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = app
        .send(Method::GET, "/api/v1/settings/security", None, &admin)
        .await;
    assert_eq!(res.json()["require_mfa"], false);
    assert_eq!(res.json()["password_policy"]["min_length"], 12);

    set_policy(&app, &admin, true).await;
    let change: Value = sqlx::query_scalar(
        "select detail from audit_log where action = 'settings.update' order by at limit 1",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(change["from"]["require_mfa"], false);
    assert_eq!(change["to"]["require_mfa"], true);

    let res = app.try_login("new@example.com", PW).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json()["mfa_enrollment_required"], true);
    let s = app.login("new@example.com", PW).await;
    let res = app
        .send(Method::GET, "/api/v1/organizations", None, &s)
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(res.json()["code"], "mfa_enrollment_required");
    let res = app
        .send(Method::GET, "/api/v1/password-policy", None, &s)
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let me = app.send(Method::GET, "/api/v1/me", None, &s).await;
    assert_eq!(me.status, StatusCode::OK);
    let status = app.send(Method::GET, "/api/v1/me/mfa", None, &s).await;
    assert_eq!(status.json()["required"], true);

    // Enrolling lifts the hold at once.
    enable(&app, &s, &user).await;
    let me = app.send(Method::GET, "/api/v1/me", None, &s).await;
    assert_eq!(me.json()["mfa_enrollment_required"], false);
    let res = app
        .send(Method::GET, "/api/v1/organizations", None, &s)
        .await;
    assert_eq!(res.status, StatusCode::OK);

    // Signing out is always allowed.
    let held = app.login("boss@example.com", PW).await;
    let res = app
        .send(Method::GET, "/api/v1/organizations", None, &held)
        .await;
    assert_eq!(res.json()["code"], "mfa_enrollment_required");
    let res = app
        .send(Method::POST, "/api/v1/auth/logout", None, &held)
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn the_password_policy_applies_to_new_users(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("root@example.com", PW, model::Role::Admin)
        .await;
    app.create_user("ro@example.com", PW, model::Role::ReadOnly)
        .await;
    let admin = app.login("root@example.com", PW).await;
    let reader = app.login("ro@example.com", PW).await;

    let policy = |min: u16| {
        json!({ "require_mfa": false, "password_policy": {
            "min_length": min, "require_uppercase": true, "require_lowercase": false,
            "require_digit": true, "require_symbol": false } })
    };
    let res = app
        .send(
            Method::PUT,
            "/api/v1/settings/security",
            Some(policy(7)),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let res = app
        .send(
            Method::PUT,
            "/api/v1/settings/security",
            Some(policy(14)),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);

    // Anyone signed in may read it.
    let res = app
        .send(Method::GET, "/api/v1/password-policy", None, &reader)
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json()["min_length"], 14);
    assert_eq!(res.json()["require_digit"], true);

    let create = |password: &str| {
        json!({ "email": "pw@example.com", "first_name": "P", "role": "read_only",
                "password": password })
    };
    let res = app
        .send(
            Method::POST,
            "/api/v1/users",
            Some(create("long but no digit or capital")),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        res.json()["detail"]
            .as_str()
            .unwrap()
            .contains("an uppercase letter and a digit"),
        "{}",
        res.json()
    );
    let res = app
        .send(
            Method::POST,
            "/api/v1/users",
            Some(create("Fourteen chars 1")),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn administrators_require_it_of_one_user(pool: PgPool) {
    let app = TestApp::new(pool);
    let root = app
        .create_user("root@example.com", PW, model::Role::Admin)
        .await;
    let user = app
        .create_user("one@example.com", PW, model::Role::Editor)
        .await;
    app.create_user("other@example.com", PW, model::Role::Editor)
        .await;
    let admin = app.login("root@example.com", PW).await;
    let path = format!("/api/v1/users/{}", user.id);

    // Not of yourself, here.
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/users/{}", root.id),
            Some(json!({ "mfa_required": true })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.json()["code"], "own_mfa_required");

    let res = app
        .send(
            Method::PATCH,
            &path,
            Some(json!({ "mfa_required": true })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    assert_eq!(res.json()["mfa_required"], true);
    let change: Value = sqlx::query_scalar(
        "select detail from audit_log where action = 'user.update' order by at desc limit 1",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(change["mfa_required"]["to"], true);

    // They are held until they enroll; others on the instance are not.
    let other = app.login("other@example.com", PW).await;
    let res = app
        .send(Method::GET, "/api/v1/organizations", None, &other)
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let s = app.login("one@example.com", PW).await;
    let me = app.send(Method::GET, "/api/v1/me", None, &s).await;
    assert_eq!(me.json()["mfa_enrollment_required"], true);
    let res = app
        .send(Method::GET, "/api/v1/organizations", None, &s)
        .await;
    assert_eq!(res.json()["code"], "mfa_enrollment_required");
    let enabled = enable(&app, &s, &user).await;
    let res = app
        .send(Method::GET, "/api/v1/organizations", None, &s)
        .await;
    assert_eq!(res.status, StatusCode::OK);

    // And they cannot turn it off while it is required.
    let res = app
        .send(
            Method::POST,
            "/api/v1/me/mfa/totp/disable",
            Some(json!({ "password": PW, "code": code(&enabled.secret) })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.json()["code"], "mfa_required_by_policy");

    // New users can be created with it required.
    let res = app
        .send(
            Method::POST,
            "/api/v1/users",
            Some(json!({ "email": "fresh@example.com", "first_name": "Fresh",
                "role": "editor", "mfa_required": true, "password": PW })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    assert_eq!(res.json()["mfa_required"], true);
}

/// With two-factor authentication on, changing the password needs a code as
/// well as the current password.
#[sqlx::test(migrator = "db::MIGRATOR")]
async fn changing_the_password_needs_a_code_with_mfa(pool: PgPool) {
    let app = TestApp::new(pool);
    let user = app
        .create_user("m@example.com", PW, model::Role::ReadOnly)
        .await;
    let s = app.login("m@example.com", PW).await;
    let on = enable(&app, &s, &user).await;
    let change = |body: Value| app.send(Method::POST, "/api/v1/me/password", Some(body), &s);
    let new = "another long password";

    let res = change(json!({ "current_password": PW, "new_password": new })).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.json()["code"], "mfa_code_required");
    let res = change(json!({ "current_password": PW, "new_password": new,
        "code": wrong_code(&on.secret) }))
    .await;
    assert_eq!(res.json()["code"], "mfa_invalid_code");
    let res = change(json!({ "current_password": PW, "new_password": new,
        "code": on.recovery_codes[0] }))
    .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.json());
    let detail: Value =
        sqlx::query_scalar("select detail from audit_log where action = 'user.password_changed'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(detail["with"], "recovery_code");
    assert!(!detail.to_string().contains(new));
}
