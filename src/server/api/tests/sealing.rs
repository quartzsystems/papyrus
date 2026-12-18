// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::{Session, TestApp};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

const PW: &str = "correct horse battery staple";
/// The RFC 6238 SHA-1 test secret, "12345678901234567890", in base32.
const OTP: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";
const VALUE: &str = "x7#Lq9!vR2@m";

/// An administrator and a password with a value, a TOTP secret and notes.
async fn stored(app: &TestApp) -> (Session, Uuid) {
    app.create_user("ada@example.com", PW, model::Role::Admin)
        .await;
    let s = app.login("ada@example.com", PW).await;
    let res = app
        .send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({ "name": "Acme" })),
            &s,
        )
        .await;
    let short = res.json()["short_id"].as_i64().unwrap();
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/organizations/{short}/passwords"),
            Some(json!({
                "name": "Router", "password": VALUE, "notes": "Rack 2",
                "otp_secret": format!("otpauth://totp/Acme:admin?secret={OTP}&issuer=Acme"),
            })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    (
        s,
        Uuid::parse_str(res.json()["id"].as_str().unwrap()).unwrap(),
    )
}

async fn key_of(app: &TestApp, id: Uuid) -> vault::DataKey {
    let mut conn = app.pool.acquire().await.unwrap();
    let org = db::passwords::organization_of(&mut *conn, id)
        .await
        .unwrap();
    db::passwords::organization_key(&mut conn, &app.state.organizations_key, org)
        .await
        .unwrap()
}

async fn reveal(app: &TestApp, s: &Session, id: Uuid, what: &str) -> StatusCode {
    app.send(
        Method::POST,
        &format!("/api/v1/passwords/{id}/{what}"),
        None,
        s,
    )
    .await
    .status
}

async fn plaintext_notes(app: &TestApp, id: Uuid) -> String {
    sqlx::query_scalar("select notes from passwords where id = $1")
        .bind(id)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn the_old_sealing_is_converted_once(pool: PgPool) {
    let app = TestApp::new(pool);
    let (s, id) = stored(&app).await;
    // As a release before this one stored it: value and secret both sealed
    // with the bare id, notes in plaintext.
    let key = key_of(&app, id).await;
    sqlx::query(
        "update passwords set password_sealed = $2, otp_sealed = $3, notes = 'Rack 2',
                notes_sealed = null where id = $1",
    )
    .bind(id)
    .bind(key.seal(VALUE.as_bytes(), id.as_bytes()).unwrap())
    .bind(key.seal(b"12345678901234567890", id.as_bytes()).unwrap())
    .execute(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        reveal(&app, &s, id, "reveal").await,
        StatusCode::INTERNAL_SERVER_ERROR
    );

    let done = db::passwords::convert_sealing(&app.pool, &app.state.organizations_key)
        .await
        .unwrap();
    assert_eq!(
        done,
        db::passwords::Conversion {
            resealed: 2,
            notes_sealed: 1
        }
    );
    let again = db::passwords::convert_sealing(&app.pool, &app.state.organizations_key)
        .await
        .unwrap();
    assert_eq!(again, db::passwords::Conversion::default());

    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{id}/reveal"),
            None,
            &s,
        )
        .await;
    assert_eq!(res.json()["password"], VALUE);
    assert_eq!(reveal(&app, &s, id, "otp").await, StatusCode::OK);
    let detail = app
        .send(Method::GET, &format!("/api/v1/passwords/{id}"), None, &s)
        .await
        .json();
    assert_eq!(detail["notes"], "Rack 2");
    assert_eq!(plaintext_notes(&app, id).await, "");
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn a_value_that_opens_with_neither_stops_the_conversion(pool: PgPool) {
    let app = TestApp::new(pool);
    let (_s, id) = stored(&app).await;
    sqlx::query("update passwords set password_sealed = $2 where id = $1")
        .bind(id)
        .bind(vec![0_u8; 48])
        .execute(&app.pool)
        .await
        .unwrap();
    let err = db::passwords::convert_sealing(&app.pool, &app.state.organizations_key)
        .await
        .unwrap_err();
    assert!(err.to_string().contains(&id.to_string()), "{err}");
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn swapped_columns_do_not_open(pool: PgPool) {
    let app = TestApp::new(pool);
    let (s, id) = stored(&app).await;
    assert_eq!(reveal(&app, &s, id, "reveal").await, StatusCode::OK);
    assert_eq!(reveal(&app, &s, id, "otp").await, StatusCode::OK);
    sqlx::query(
        "update passwords set password_sealed = otp_sealed, otp_sealed = password_sealed
         where id = $1",
    )
    .bind(id)
    .execute(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        reveal(&app, &s, id, "reveal").await,
        StatusCode::INTERNAL_SERVER_ERROR
    );
    assert_eq!(
        reveal(&app, &s, id, "otp").await,
        StatusCode::INTERNAL_SERVER_ERROR
    );
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn notes_are_never_stored_in_plaintext(pool: PgPool) {
    let app = TestApp::new(pool);
    let (s, id) = stored(&app).await;
    assert_eq!(plaintext_notes(&app, id).await, "");
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/passwords/{id}"),
            Some(json!({ "notes": "Rack 3, port 7" })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    assert_eq!(res.json()["notes"], "Rack 3, port 7");
    assert_eq!(plaintext_notes(&app, id).await, "");
    // Lists leave them out; the log says only that they changed.
    let org: i64 = sqlx::query_scalar(
        "select o.short_id from organizations o join passwords p on p.organization_id = o.id
         where p.id = $1",
    )
    .bind(id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    let list = app
        .send(
            Method::GET,
            &format!("/api/v1/organizations/{org}/passwords"),
            None,
            &s,
        )
        .await;
    assert!(
        !list.body.windows(4).any(|w| w == b"Rack"),
        "{}",
        list.json()
    );
    let detail: serde_json::Value =
        sqlx::query_scalar("select detail from audit_log where action = 'password.update'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(detail["notes"], "changed", "{detail}");
    assert!(!detail.to_string().contains("Rack"), "{detail}");
    // Emptied, they are gone.
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/passwords/{id}"),
            Some(json!({ "notes": "" })),
            &s,
        )
        .await;
    assert_eq!(res.json()["notes"], "");
    let sealed: Option<Vec<u8>> =
        sqlx::query_scalar("select notes_sealed from passwords where id = $1")
            .bind(id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert!(sealed.is_none());
}
