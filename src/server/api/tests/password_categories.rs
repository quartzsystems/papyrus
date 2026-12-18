// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The Admin list of password categories: suggested in every organization,
//! renamed on the passwords that have them, and kept only by administrators.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::{Session, TestApp};
use serde_json::{Value, json};
use sqlx::PgPool;

const PW: &str = "correct horse battery staple";

async fn organization(app: &TestApp, s: &Session, name: &str) -> String {
    let res = app
        .send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({ "name": name })),
            s,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    format!(
        "/api/v1/organizations/{}",
        res.json()["short_id"].as_i64().unwrap()
    )
}

async fn password(app: &TestApp, s: &Session, base: &str, name: &str, category: &str) -> String {
    let res = app
        .send(
            Method::POST,
            &format!("{base}/passwords"),
            Some(json!({ "name": name, "category": category })),
            s,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    res.json()["id"].as_str().unwrap().to_owned()
}

fn find(list: &Value, name: &str) -> Option<Value> {
    list.as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == name)
        .cloned()
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn administrators_keep_the_list_and_every_organization_is_offered_it(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("admin@example.com", PW, model::Role::Admin)
        .await;
    app.create_user("manager@example.com", PW, model::Role::Manager)
        .await;
    let admin = app.login("admin@example.com", PW).await;
    let manager = app.login("manager@example.com", PW).await;

    // None to start with.
    let list = app
        .send(Method::GET, "/api/v1/password-categories", None, &admin)
        .await
        .json();
    assert_eq!(list, json!([]));
    let res = app
        .send(
            Method::POST,
            "/api/v1/password-categories",
            Some(json!({ "name": " Network " })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    assert_eq!(res.json()["name"], "Network");
    assert_eq!(res.json()["password_count"], 0);
    let network_id = res.json()["id"].as_str().unwrap().to_owned();

    // Only administrators see or change it.
    let res = app
        .send(Method::GET, "/api/v1/password-categories", None, &manager)
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = app
        .send(
            Method::POST,
            "/api/v1/password-categories",
            Some(json!({ "name": "Printers" })),
            &manager,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    let res = app
        .send(
            Method::POST,
            "/api/v1/password-categories",
            Some(json!({ "name": " network " })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.json()["code"], "name_taken");
    let res = app
        .send(
            Method::POST,
            "/api/v1/password-categories",
            Some(json!({ "name": " " })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Passwords in two organizations: counted without regard to case.
    let acme = organization(&app, &admin, "Acme").await;
    let globex = organization(&app, &admin, "Globex").await;
    let router = password(&app, &admin, &acme, "Core Router", "Network").await;
    password(&app, &admin, &globex, "Switch", "network").await;
    password(&app, &admin, &globex, "Mail", "Mail Relays").await;
    let res = app
        .send(
            Method::POST,
            "/api/v1/password-categories",
            Some(json!({ "name": "Mail Relays" })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED);
    assert_eq!(res.json()["password_count"], 1);

    // Every organization is offered the list; its own categories come apart.
    let acme_list = app
        .send(Method::GET, &format!("{acme}/passwords"), None, &admin)
        .await
        .json();
    assert_eq!(acme_list["categories"], json!(["Network"]));
    let standard = acme_list["standard_categories"].as_array().unwrap();
    assert!(standard.contains(&json!("Mail Relays")));
    assert!(standard.contains(&json!("Network")));

    // Renaming renames every password that has it, in every organization.
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/password-categories/{network_id}"),
            Some(json!({ "name": "Networking" })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    assert_eq!(res.json()["name"], "Networking");
    assert_eq!(res.json()["password_count"], 2);
    let p = app
        .send(
            Method::GET,
            &format!("/api/v1/passwords/{router}"),
            None,
            &admin,
        )
        .await
        .json();
    assert_eq!(p["category"], "Networking");
    let globex_list = app
        .send(Method::GET, &format!("{globex}/passwords"), None, &admin)
        .await
        .json();
    assert_eq!(
        globex_list["categories"],
        json!(["Mail Relays", "Networking"])
    );
    let audit =
        db::audit::for_resource(&app.pool, "password_category", network_id.parse().unwrap())
            .await
            .unwrap();
    let rename = audit
        .iter()
        .find(|e| e.action == "password_category.rename")
        .unwrap();
    assert_eq!(rename.detail["name"]["from"], "Network");
    assert_eq!(rename.detail["passwords_renamed"], 2);

    // Archived: no longer offered, and the passwords keep it.
    let path = format!("/api/v1/password-categories/{network_id}/archive");
    let res = app.send(Method::POST, &path, None, &manager).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = app.send(Method::POST, &path, None, &admin).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let res = app.send(Method::POST, &path, None, &admin).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    let list = app
        .send(Method::GET, "/api/v1/password-categories", None, &admin)
        .await
        .json();
    assert!(find(&list, "Networking").is_none());
    let acme_list = app
        .send(Method::GET, &format!("{acme}/passwords"), None, &admin)
        .await
        .json();
    assert!(
        !acme_list["standard_categories"]
            .as_array()
            .unwrap()
            .contains(&json!("Networking"))
    );
    assert_eq!(acme_list["categories"], json!(["Networking"]));
}
