// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Stored passwords: folders, sealed values, one-time codes, reveal auditing,
//! archiving and who may do what.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::{Session, TestApp};
use serde_json::{Value, json};
use sqlx::PgPool;

const PW: &str = "correct horse battery staple";
/// The RFC 6238 SHA-1 test secret, "12345678901234567890", in base32.
const OTP: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

async fn organization(app: &TestApp, s: &Session, name: &str) -> Value {
    let res = app
        .send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({ "name": name })),
            s,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    res.json()
}

async fn audit_actions(app: &TestApp) -> Vec<String> {
    sqlx::query_scalar("select action from audit_log order by at, id")
        .fetch_all(&app.pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn store_reveal_and_change_passwords(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("root@example.com", PW, model::Role::Admin)
        .await;
    let s = app.login("root@example.com", PW).await;
    let org = organization(&app, &s, "Acme").await;
    let short = org["short_id"].as_i64().unwrap();
    let base = format!("/api/v1/organizations/{short}");

    let res = app
        .send(
            Method::POST,
            &format!("{base}/password-folders"),
            Some(json!({ "name": "Network" })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED);
    let folder = res.json()["id"].as_str().unwrap().to_owned();
    let res = app
        .send(
            Method::POST,
            &format!("{base}/password-folders"),
            Some(json!({ "name": "network" })),
            &s,
        )
        .await;
    assert_eq!(res.json()["code"], "folder_name_taken");

    let res = app
        .send(
            Method::POST,
            &format!("{base}/passwords"),
            Some(json!({
                "name": "Core Router", "folder_id": folder, "username": "admin",
                "password": "x7#Lq9!vR2@m", "url": "10.0.0.1:8443",
                "category": "Network", "notes": "Rack 2",
                "otp_secret": format!("otpauth://totp/Acme:admin?secret={OTP}&issuer=Acme"),
            })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    let p = res.json();
    let id = p["id"].as_str().unwrap().to_owned();
    assert_eq!(p["has_password"], true);
    assert_eq!(p["has_otp"], true);
    assert_eq!(p["strength"], 3);
    assert_eq!(p["type"], "general");
    assert_eq!(p["folder_name"], "Network");
    assert!(p.get("password").is_none() && p.get("otp_secret").is_none());
    let short_id = p["short_id"].as_i64().unwrap();
    assert!((100_000_000..1_000_000_000).contains(&short_id));

    // Neither the value nor the secret is stored in the clear.
    let sealed: (Vec<u8>, Vec<u8>) =
        sqlx::query_as("select password_sealed, otp_sealed from passwords where id = $1::uuid")
            .bind(&id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert!(!sealed.0.windows(4).any(|w| w == b"x7#L"));
    assert!(!sealed.1.windows(5).any(|w| w == b"12345"));

    // Read by short id; listing has no secrets.
    let res = app
        .send(
            Method::GET,
            &format!("/api/v1/passwords/{short_id}"),
            None,
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json()["notes"], "Rack 2");
    let list = app
        .send(Method::GET, &format!("{base}/passwords"), None, &s)
        .await
        .json();
    assert_eq!(list["passwords"].as_array().unwrap().len(), 1);
    assert_eq!(list["folders"][0]["name"], "Network");
    assert_eq!(list["categories"], json!(["Network"]));
    assert!(!list.to_string().contains("x7#L"));

    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{id}/reveal"),
            None,
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json()["password"], "x7#Lq9!vR2@m");
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{id}/otp"),
            None,
            &s,
        )
        .await;
    let code = res.json();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let expected = authn::totp::generate(&authn::totp::Secret::from_base32(OTP).unwrap(), now);
    // The step may have just turned over between the two.
    let previous = authn::totp::generate(&authn::totp::Secret::from_base32(OTP).unwrap(), now - 1);
    assert!(
        code["code"] == expected.as_str() || code["code"] == previous.as_str(),
        "{code}"
    );
    assert_eq!(code["period"], 30);
    let actions = audit_actions(&app).await;
    assert!(actions.contains(&"password.reveal".to_owned()));
    assert!(actions.contains(&"password.otp".to_owned()));

    // Change the value; leave the secret; take it out of its folder.
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/passwords/{id}"),
            Some(json!({ "password": "password", "folder_id": null })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    assert_eq!(res.json()["strength"], 0);
    assert_eq!(res.json()["folder_id"], Value::Null);
    assert_eq!(res.json()["has_otp"], true);
    let change: Value = sqlx::query_scalar(
        "select detail from audit_log where action = 'password.update' order by at desc limit 1",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(change["password"], "changed");
    assert!(!change.to_string().contains("\"password\":\"password\""));

    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/passwords/{id}"),
            Some(json!({ "otp_secret": "", "url": "javascript:alert(1)" })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/passwords/{id}"),
            Some(json!({ "otp_secret": "" })),
            &s,
        )
        .await;
    assert_eq!(res.json()["has_otp"], false);
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{id}/otp"),
            None,
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    // Archive, then it is read-only until restored.
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{id}/archive"),
            None,
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert!(res.json()["archived_at"].is_string());
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/passwords/{id}"),
            Some(json!({ "name": "x" })),
            &s,
        )
        .await;
    assert_eq!(res.json()["code"], "archived");
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{id}/restore"),
            None,
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json()["archived_at"], Value::Null);

    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/password-folders/{folder}"),
            Some(json!({ "name": "Networking" })),
            &s,
        )
        .await;
    assert_eq!(res.json()["name"], "Networking");
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn passwords_follow_access_and_permissions(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("root@example.com", PW, model::Role::Admin)
        .await;
    let admin = app.login("root@example.com", PW).await;
    let acme = organization(&app, &admin, "Acme").await;
    let globex = organization(&app, &admin, "Globex").await;
    let res = app
        .send(
            Method::POST,
            &format!(
                "/api/v1/organizations/{}/passwords",
                acme["id"].as_str().unwrap()
            ),
            Some(json!({ "name": "Wi-Fi", "password": "hunter22" })),
            &admin,
        )
        .await;
    let id = res.json()["id"].as_str().unwrap().to_owned();

    // A read-only user of Globex only: Acme's password does not exist for them.
    let res = app
        .send(
            Method::POST,
            "/api/v1/users",
            Some(
                json!({ "email": "ro@example.com", "first_name": "Read", "role": "read_only",
                "all_organizations": false,
                "organization_ids": [globex["id"]], "password": PW }),
            ),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    let outsider = app.first_login("ro@example.com", PW).await;
    for (method, path) in [
        (Method::GET, format!("/api/v1/passwords/{id}")),
        (Method::POST, format!("/api/v1/passwords/{id}/reveal")),
    ] {
        let res = app.send(method, &path, None, &outsider).await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{path}");
    }
    let res = app
        .send(
            Method::GET,
            &format!(
                "/api/v1/organizations/{}/passwords",
                acme["id"].as_str().unwrap()
            ),
            None,
            &outsider,
        )
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    // Read-only users of Acme reveal, but do not change.
    let res = app
        .send(
            Method::POST,
            "/api/v1/users",
            Some(
                json!({ "email": "ro2@example.com", "first_name": "Read", "role": "read_only",
                "password": PW }),
            ),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED);
    let reader = app.first_login("ro2@example.com", PW).await;
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{id}/reveal"),
            None,
            &reader,
        )
        .await;
    assert_eq!(res.json()["password"], "hunter22");
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/passwords/{id}"),
            Some(json!({ "name": "x" })),
            &reader,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{id}/archive"),
            None,
            &reader,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    // Archived organizations keep their passwords read-only.
    let res = app
        .send(
            Method::POST,
            &format!(
                "/api/v1/organizations/{}/archive",
                acme["id"].as_str().unwrap()
            ),
            None,
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/passwords/{id}"),
            Some(json!({ "name": "x" })),
            &admin,
        )
        .await;
    assert_eq!(res.json()["code"], "archived");
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{id}/reveal"),
            None,
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn access_limits_who_sees_a_password(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("root@example.com", PW, model::Role::Admin)
        .await;
    let admin = app.login("root@example.com", PW).await;
    let org = organization(&app, &admin, "Acme").await;
    let org_id = org["id"].as_str().unwrap().to_owned();
    for email in ["ed@example.com", "eve@example.com"] {
        let res = app
            .send(
                Method::POST,
                "/api/v1/users",
                Some(
                    json!({ "email": email, "first_name": "E", "role": "editor", "password": PW }),
                ),
                &admin,
            )
            .await;
        assert_eq!(res.status, StatusCode::CREATED);
    }
    let ed = app.first_login("ed@example.com", PW).await;
    let eve = app.first_login("eve@example.com", PW).await;
    let options = app
        .send(
            Method::GET,
            &format!("/api/v1/organizations/{org_id}/password-access"),
            None,
            &ed,
        )
        .await
        .json();
    let eve_id = options["users"]
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["email"] == "eve@example.com")
        .unwrap()["id"]
        .clone();

    // Ed's private password: Ed and administrators see it, Eve does not.
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/organizations/{org_id}/passwords"),
            Some(json!({ "name": "Ed's", "password": "x", "access": "private" })),
            &ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    assert_eq!(res.json()["access"], "private");
    let id = res.json()["id"].as_str().unwrap().to_owned();
    let count = |s: &common::Session| {
        let app = &app;
        let path = format!("/api/v1/organizations/{org_id}");
        let s = s.clone();
        async move { app.send(Method::GET, &path, None, &s).await.json()["password_count"].clone() }
    };
    assert_eq!(count(&ed).await, 1);
    assert_eq!(count(&eve).await, 0);
    assert_eq!(count(&admin).await, 1);
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{id}/reveal"),
            None,
            &eve,
        )
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    let list = app
        .send(
            Method::GET,
            &format!("/api/v1/organizations/{org_id}/passwords"),
            None,
            &eve,
        )
        .await
        .json();
    assert_eq!(list["passwords"], json!([]));

    // Shared with Eve by name.
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/passwords/{id}"),
            Some(json!({ "access": "specific", "access_user_ids": [eve_id] })),
            &ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    assert_eq!(res.json()["access_user_ids"], json!([eve_id]));
    assert_eq!(count(&eve).await, 1);
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{id}/reveal"),
            None,
            &eve,
        )
        .await;
    assert_eq!(res.json()["password"], "x");

    // Deleting a folder keeps its passwords.
    let folder = app
        .send(
            Method::POST,
            &format!("/api/v1/organizations/{org_id}/password-folders"),
            Some(json!({ "name": "Temp" })),
            &admin,
        )
        .await
        .json()["id"]
        .clone();
    app.send(
        Method::PATCH,
        &format!("/api/v1/passwords/{id}"),
        Some(json!({ "folder_id": folder })),
        &ed,
    )
    .await;
    let res = app
        .send(
            Method::DELETE,
            &format!("/api/v1/password-folders/{}", folder.as_str().unwrap()),
            None,
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let res = app
        .send(Method::GET, &format!("/api/v1/passwords/{id}"), None, &ed)
        .await;
    assert_eq!(res.json()["folder_id"], Value::Null);
}
