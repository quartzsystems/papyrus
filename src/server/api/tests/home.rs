// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! An organization's home page: Quick Notes, the dashboard and the activity
//! feed, each showing only what the viewer may see.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::{Session, TestApp};
use serde_json::{Value, json};
use sqlx::PgPool;

const PW: &str = "correct horse battery staple";

async fn user(app: &TestApp, admin: &Session, email: &str, role: &str) -> Session {
    let res = app
        .send(
            Method::POST,
            "/api/v1/users",
            Some(json!({ "email": email, "first_name": "Eve", "role": role, "password": PW })),
            admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    app.first_login(email, PW).await
}

async fn create(app: &TestApp, s: &Session, uri: &str, body: Value) -> Value {
    let res = app.send(Method::POST, uri, Some(body), s).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    res.json()
}

fn names(list: &Value) -> Vec<&str> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|i| i["name"].as_str().unwrap())
        .collect()
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn home_shows_only_what_the_viewer_may_see(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_named_user("root@example.com", PW, model::Role::Admin, "Ada", "Root")
        .await;
    let admin = app.login("root@example.com", PW).await;
    let org = create(
        &app,
        &admin,
        "/api/v1/organizations",
        json!({ "name": "Acme" }),
    )
    .await;
    let id = org["id"].as_str().unwrap().to_owned();
    let base = format!("/api/v1/organizations/{id}");

    let weak = create(
        &app,
        &admin,
        &format!("{base}/passwords"),
        json!({ "name": "Router", "password": "password" }),
    )
    .await;
    create(
        &app,
        &admin,
        &format!("{base}/passwords"),
        json!({ "name": "Vault", "password": "correct horse battery staple 42",
                "access": "private" }),
    )
    .await;
    let doc = create(
        &app,
        &admin,
        &format!("{base}/documents"),
        json!({ "name": "Runbook" }),
    )
    .await;

    // Opening an item counts it, for the opener and for Popular.
    let weak_id = weak["id"].as_str().unwrap();
    let (status, _) = app
        .get_as(&format!("/api/v1/passwords/{weak_id}"), &admin)
        .await;
    assert_eq!(status, StatusCode::OK);
    let doc_id = doc["id"].as_str().unwrap();
    let (status, _) = app
        .get_as(&format!("/api/v1/documents/{doc_id}"), &admin)
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, home) = app.get_as(&format!("{base}/home"), &admin).await;
    assert_eq!(status, StatusCode::OK, "{home}");
    assert_eq!(home["quick_notes"], "");
    assert_eq!(home["can_edit_quick_notes"], true);
    assert_eq!(home["password_strength"]["total"], 2);
    assert_eq!(home["password_strength"]["counts"][0], 1);
    assert_eq!(names(&home["recently_viewed"]), ["Runbook", "Router"]);
    assert_eq!(names(&home["popular_passwords"]), ["Router"]);
    // Vault has not been opened.
    assert_eq!(home["health"]["not_viewed"], 1);
    assert_eq!(home["health"]["stale"], 0);
    assert_eq!(home["recently_updated"].as_array().unwrap().len(), 3);

    // Quick Notes: Markdown, kept as written, recorded once per change.
    let notes = "## CSM\nJosie\n\n- VIP";
    let res = app
        .send(
            Method::PUT,
            &format!("{base}/quick-notes"),
            Some(json!({ "quick_notes": notes })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    let res = app
        .send(
            Method::PUT,
            &format!("{base}/quick-notes"),
            Some(json!({ "quick_notes": notes })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let res = app
        .send(
            Method::PUT,
            &format!("{base}/quick-notes"),
            Some(json!({ "quick_notes": "x".repeat(20_001) })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let (_, home) = app.get_as(&format!("{base}/home"), &admin).await;
    assert_eq!(home["quick_notes"], notes);

    let (status, feed) = app.get_as(&format!("{base}/activity"), &admin).await;
    assert_eq!(status, StatusCode::OK, "{feed}");
    let actions: Vec<&str> = feed
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["action"].as_str().unwrap())
        .collect();
    assert_eq!(
        actions,
        [
            "organization.quick_notes_update",
            "document.create",
            "password.create",
            "password.create",
            "organization.create",
        ]
    );
    assert_eq!(feed[0]["actor_name"], "Ada Root");
    assert_eq!(feed[0]["item"], Value::Null);
    assert_eq!(feed[1]["item"]["name"], "Runbook");
    assert_eq!(feed[1]["item"]["kind"], "document");

    // A reader sees neither the private password nor its creation, and
    // cannot change the Quick Notes.
    let reader = user(&app, &admin, "ro@example.com", "read_only").await;
    let (status, home) = app.get_as(&format!("{base}/home"), &reader).await;
    assert_eq!(status, StatusCode::OK, "{home}");
    assert_eq!(home["quick_notes"], notes);
    assert_eq!(home["can_edit_quick_notes"], false);
    assert_eq!(home["password_strength"]["total"], 1);
    assert_eq!(home["recently_viewed"].as_array().unwrap().len(), 0);
    assert_eq!(names(&home["popular_passwords"]), ["Router"]);
    let (_, feed) = app.get_as(&format!("{base}/activity"), &reader).await;
    let created: Vec<&str> = feed
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["action"] == "password.create")
        .map(|a| a["item"]["name"].as_str().unwrap())
        .collect();
    assert_eq!(created, ["Router"]);
    let res = app
        .send(
            Method::PUT,
            &format!("{base}/quick-notes"),
            Some(json!({ "quick_notes": "mine" })),
            &reader,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    let (status, _) = app
        .get_as(&format!("{base}/activity?limit=0"), &admin)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
