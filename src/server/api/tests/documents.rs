// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Documents: folders, moving, archiving, who changed what, and who may.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::TestApp;
use serde_json::{Value, json};
use sqlx::PgPool;

const PW: &str = "correct horse battery staple";

async fn audit_actions(app: &TestApp) -> Vec<String> {
    sqlx::query_scalar("select action from audit_log where action like 'document%' order by at, id")
        .fetch_all(&app.pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn documents_folders_and_who_changed_them(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_named_user("ann@example.com", PW, model::Role::Admin, "Ann", "Admin")
        .await;
    app.create_named_user("ed@example.com", PW, model::Role::Editor, "Ed", "Editor")
        .await;
    app.create_named_user("ro@example.com", PW, model::Role::ReadOnly, "Rae", "Reader")
        .await;
    let ann = app.login("ann@example.com", PW).await;
    let res = app
        .send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({ "name": "Acme" })),
            &ann,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED);
    let org = res.json()["short_id"].as_i64().unwrap();
    // Editors and readers see every organization by default.
    let ed = app.login("ed@example.com", PW).await;
    let ro = app.login("ro@example.com", PW).await;
    let base = format!("/api/v1/organizations/{org}");

    let res = app
        .send(
            Method::POST,
            &format!("{base}/document-folders"),
            Some(json!({ "name": "Network" })),
            &ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    let folder = res.json()["id"].as_str().unwrap().to_owned();
    let res = app
        .send(
            Method::POST,
            &format!("{base}/document-folders"),
            Some(json!({ "name": "network" })),
            &ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.json()["code"], "folder_name_taken");

    let res = app
        .send(
            Method::POST,
            &format!("{base}/documents"),
            Some(json!({ "name": " Runbook ", "folder_id": folder })),
            &ann,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    let doc = res.json();
    let id = doc["id"].as_str().unwrap().to_owned();
    assert_eq!(doc["name"], "Runbook");
    assert_eq!(doc["folder_id"], folder.as_str());
    assert_eq!(doc["created_by_name"], "Ann Admin");
    assert_eq!(doc["updated_at"], Value::Null);
    assert_eq!(doc["updated_by_name"], Value::Null);

    // Readers can list but not change.
    let list = app
        .send(Method::GET, &format!("{base}/documents"), None, &ro)
        .await;
    assert_eq!(list.status, StatusCode::OK);
    assert_eq!(list.json()["folders"][0]["name"], "Network");
    assert_eq!(list.json()["documents"][0]["id"], id.as_str());
    for (method, path, body) in [
        (
            Method::POST,
            format!("{base}/documents"),
            json!({ "name": "x" }),
        ),
        (
            Method::POST,
            format!("{base}/document-folders"),
            json!({ "name": "x" }),
        ),
        (
            Method::PATCH,
            format!("/api/v1/documents/{id}"),
            json!({ "folder_id": null }),
        ),
        (
            Method::POST,
            format!("/api/v1/documents/{id}/archive"),
            json!({}),
        ),
        (
            Method::DELETE,
            format!("/api/v1/document-folders/{folder}"),
            json!({}),
        ),
    ] {
        let res = app.send(method.clone(), &path, Some(body), &ro).await;
        assert_eq!(res.status, StatusCode::FORBIDDEN, "{method} {path}");
    }

    // Moving out of the folder is not a change to the document.
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/documents/{id}"),
            Some(json!({ "folder_id": null })),
            &ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    assert_eq!(res.json()["folder_id"], Value::Null);
    assert_eq!(res.json()["updated_at"], Value::Null);

    // Renaming is, by Ed; Ann stays the owner.
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/documents/{id}"),
            Some(json!({ "name": "Run book" })),
            &ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json()["updated_by_name"], "Ed Editor");
    assert_ne!(res.json()["updated_at"], Value::Null);
    assert_eq!(res.json()["created_by_name"], "Ann Admin");

    // A folder of another organization is refused.
    let other = app
        .send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({ "name": "Other" })),
            &ann,
        )
        .await
        .json()["short_id"]
        .as_i64()
        .unwrap();
    let theirs = app
        .send(
            Method::POST,
            &format!("/api/v1/organizations/{other}/document-folders"),
            Some(json!({ "name": "Network" })),
            &ann,
        )
        .await
        .json()["id"]
        .clone();
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/documents/{id}"),
            Some(json!({ "folder_id": theirs })),
            &ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    // The sidebar counts documents that are not archived.
    let count = || {
        let app = &app;
        let path = base.clone();
        let s = ann.clone();
        async move { app.send(Method::GET, &path, None, &s).await.json()["document_count"].clone() }
    };
    assert_eq!(count().await, 1);
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/documents/{id}/archive"),
            None,
            &ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_ne!(res.json()["archived_at"], Value::Null);
    assert_eq!(count().await, 0);
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/documents/{id}"),
            Some(json!({ "folder_id": folder })),
            &ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/documents/{id}/restore"),
            None,
            &ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json()["archived_at"], Value::Null);

    // Deleting a folder keeps its documents, at the top level.
    app.send(
        Method::PATCH,
        &format!("/api/v1/documents/{id}"),
        Some(json!({ "folder_id": folder })),
        &ed,
    )
    .await;
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/document-folders/{folder}"),
            Some(json!({ "name": "Servers" })),
            &ed,
        )
        .await;
    assert_eq!(res.json()["name"], "Servers");
    let res = app
        .send(
            Method::DELETE,
            &format!("/api/v1/document-folders/{folder}"),
            None,
            &ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let short = doc["short_id"].as_i64().unwrap();
    let res = app
        .send(
            Method::GET,
            &format!("/api/v1/documents/{short}"),
            None,
            &ro,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json()["folder_id"], Value::Null);

    assert_eq!(
        audit_actions(&app).await,
        [
            "document_folder.create",
            "document.create",
            "document.update",
            "document.update",
            "document_folder.create",
            "document.archive",
            "document.restore",
            "document.update",
            "document_folder.rename",
            "document_folder.delete",
        ]
    );
}
