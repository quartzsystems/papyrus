// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! A document's text: drafts, publishing, revisions; who may see a document;
//! the passwords, attachments and related items it shows.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::{Session, TestApp};
use serde_json::{Value, json};
use sqlx::PgPool;

const PW: &str = "correct horse battery staple";

struct World {
    app: TestApp,
    ann: Session,
    ed: Session,
    ro: Session,
    ro_id: String,
    org: i64,
}

/// Ann (admin), Ed (editor) and Rae (read-only), and organization Acme.
async fn world(pool: PgPool) -> World {
    let app = TestApp::new(pool);
    app.create_named_user("ann@example.com", PW, model::Role::Admin, "Ann", "Admin")
        .await;
    app.create_named_user("ed@example.com", PW, model::Role::Editor, "Ed", "Editor")
        .await;
    let ro_user = app
        .create_named_user("ro@example.com", PW, model::Role::ReadOnly, "Rae", "Reader")
        .await;
    let ann = app.login("ann@example.com", PW).await;
    let ed = app.login("ed@example.com", PW).await;
    let ro = app.login("ro@example.com", PW).await;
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
    World {
        app,
        ann,
        ed,
        ro,
        ro_id: ro_user.id.as_uuid().to_string(),
        org,
    }
}

async fn create_document(w: &World, name: &str, by: &Session) -> Value {
    let res = w
        .app
        .send(
            Method::POST,
            &format!("/api/v1/organizations/{}/documents", w.org),
            Some(json!({ "name": name })),
            by,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    res.json()
}

async fn actions(app: &TestApp, like: &str) -> Vec<String> {
    sqlx::query_scalar("select action from audit_log where action like $1 order by at, id")
        .bind(like)
        .fetch_all(&app.pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn drafts_publish_as_revisions(pool: PgPool) {
    let w = world(pool).await;
    let app = &w.app;
    let doc = create_document(&w, "Runbook", &w.ed).await;
    let id = doc["id"].as_str().unwrap().to_owned();
    let short = doc["short_id"].as_i64().unwrap();
    assert_eq!(doc["access"], "organization");
    assert_eq!(doc["has_draft"], false);
    assert!(doc["published_at"].is_null());

    let (status, c) = app
        .get_as(&format!("/api/v1/documents/{short}/content"), &w.ed)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(c["content"], "");
    assert_eq!(c["editable"], true);
    assert!(c["version"].is_null());
    assert!(c["draft"].is_null());

    // HTML is cleaned on save; Markdown and code stay as written.
    let text = "# Restore\n\nPress <kbd onclick=\"x()\">F8</kbd>.\n\n<script>alert(1)</script>\n\n```\n<script>kept</script>\n```\n";
    let res = app
        .send(
            Method::PUT,
            &format!("/api/v1/documents/{id}/draft"),
            Some(json!({ "content": text })),
            &w.ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    let cleaned = "# Restore\n\nPress <kbd>F8</kbd>.\n\n\n\n```\n<script>kept</script>\n```\n";
    assert_eq!(res.json()["draft"], cleaned);
    assert_eq!(res.json()["draft_saved_by_name"], "Ed Editor");
    assert_eq!(res.json()["content"], "");
    // Saving the same text again is no change.
    let res = app
        .send(
            Method::PUT,
            &format!("/api/v1/documents/{id}/draft"),
            Some(json!({ "content": text })),
            &w.ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);

    // Readers see neither the draft nor a way to edit, and cannot save one.
    let (_, c) = app
        .get_as(&format!("/api/v1/documents/{id}/content"), &w.ro)
        .await;
    assert_eq!(c["editable"], false);
    assert!(c["draft"].is_null());
    let res = app
        .send(
            Method::PUT,
            &format!("/api/v1/documents/{id}/draft"),
            Some(json!({ "content": "x" })),
            &w.ro,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/documents/{id}/publish"),
            None,
            &w.ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    assert_eq!(res.json()["version"], 1);
    assert_eq!(res.json()["content"], cleaned);
    assert!(res.json()["draft"].is_null());
    assert_eq!(res.json()["published_by_name"], "Ed Editor");
    let (_, c) = app
        .get_as(&format!("/api/v1/documents/{id}/content"), &w.ro)
        .await;
    assert_eq!(c["content"], cleaned);
    let (_, d) = app.get_as(&format!("/api/v1/documents/{id}"), &w.ro).await;
    assert_eq!(d["updated_by_name"], "Ed Editor");
    assert!(d["published_at"].is_string());

    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/documents/{id}/publish"),
            None,
            &w.ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.json()["code"], "nothing_to_publish");

    app.send(
        Method::PUT,
        &format!("/api/v1/documents/{id}/draft"),
        Some(json!({ "content": "Second" })),
        &w.ann,
    )
    .await;
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/documents/{id}/publish"),
            None,
            &w.ann,
        )
        .await;
    assert_eq!(res.json()["version"], 2);

    let (status, list) = app
        .get_as(&format!("/api/v1/documents/{short}/revisions"), &w.ro)
        .await;
    assert_eq!(status, StatusCode::OK);
    let versions: Vec<i64> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["version"].as_i64().unwrap())
        .collect();
    assert_eq!(versions, [2, 1]);
    assert_eq!(list[0]["created_by_name"], "Ann Admin");
    let (status, r) = app
        .get_as(&format!("/api/v1/documents/{id}/revisions/1"), &w.ro)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(r["content"], cleaned);
    assert_eq!(r["name"], "Runbook");
    let (status, _) = app
        .get_as(&format!("/api/v1/documents/{id}/revisions/9"), &w.ro)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Restoring puts a revision into the draft; discarding throws it away.
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/documents/{id}/revisions/1/restore"),
            None,
            &w.ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    assert_eq!(res.json()["draft"], cleaned);
    assert_eq!(res.json()["content"], "Second");
    let res = app
        .send(
            Method::DELETE,
            &format!("/api/v1/documents/{id}/draft"),
            None,
            &w.ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert!(res.json()["draft"].is_null());
    let res = app
        .send(
            Method::DELETE,
            &format!("/api/v1/documents/{id}/draft"),
            None,
            &w.ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);

    // Archived documents keep their text but take no changes.
    app.send(
        Method::POST,
        &format!("/api/v1/documents/{id}/archive"),
        None,
        &w.ed,
    )
    .await;
    let res = app
        .send(
            Method::PUT,
            &format!("/api/v1/documents/{id}/draft"),
            Some(json!({ "content": "x" })),
            &w.ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);

    assert_eq!(
        actions(app, "document.%").await,
        [
            "document.create",
            "document.draft_save",
            "document.publish",
            "document.draft_save",
            "document.publish",
            "document.revision_restore",
            "document.draft_discard",
            "document.archive",
        ]
    );
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn canvases_have_no_text(pool: PgPool) {
    let w = world(pool).await;
    let res = w
        .app
        .send(
            Method::POST,
            &format!("/api/v1/organizations/{}/documents", w.org),
            Some(json!({ "name": "Rack", "kind": "canvas" })),
            &w.ed,
        )
        .await;
    let id = res.json()["id"].as_str().unwrap().to_owned();
    let res = w
        .app
        .send(
            Method::PUT,
            &format!("/api/v1/documents/{id}/draft"),
            Some(json!({ "content": "x" })),
            &w.ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.json()["code"], "not_text");
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn canvases_save_their_nodes(pool: PgPool) {
    let w = world(pool).await;
    let app = &w.app;
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/organizations/{}/documents", w.org),
            Some(json!({ "name": "Rack", "kind": "canvas" })),
            &w.ed,
        )
        .await;
    let id = res.json()["id"].as_str().unwrap().to_owned();
    let canvas = format!("/api/v1/documents/{id}/canvas");

    let (status, empty) = app.get_as(&canvas, &w.ed).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(empty, json!({ "nodes": [], "editable": true }));
    assert_eq!(app.get_as(&canvas, &w.ro).await.1["editable"], false);

    let card = json!({ "id": "a", "kind": "card", "x": 20.0, "y": 40.0, "width": 240.0,
                       "height": 60.0, "text": "**Core** switch", "color": "cyan",
                       "shape": "diamond", "align": "center", "outline": "dashed" });
    let group = json!({ "id": "g", "kind": "group", "x": 0.0, "y": 0.0, "width": 400.0,
                        "height": 200.0, "text": "Rack 1" });
    let body = json!({ "nodes": [group, card] });
    let res = app
        .send(Method::PUT, &canvas, Some(body.clone()), &w.ro)
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = app
        .send(Method::PUT, &canvas, Some(body.clone()), &w.ed)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    let (_, saved) = app.get_as(&canvas, &w.ro).await;
    assert_eq!(saved["nodes"], body["nodes"]);
    // Saving the same again records nothing.
    app.send(Method::PUT, &canvas, Some(body), &w.ed).await;
    assert_eq!(
        actions(app, "document.canvas%").await,
        ["document.canvas_save"]
    );

    // Broken rules, and pictures not attached to it, are refused.
    for nodes in [
        json!([{ "id": "a", "kind": "card", "x": 0, "y": 0, "width": 0, "height": 60 }]),
        json!([{ "id": "a", "kind": "card", "x": 0, "y": 0, "width": 50, "height": 60,
                 "color": "magenta" }]),
        json!([{ "id": "m", "kind": "media", "x": 0, "y": 0, "width": 50, "height": 60,
                 "attachment": "0192f0c4-0000-7000-8000-000000000001" }]),
    ] {
        let res = app
            .send(Method::PUT, &canvas, Some(json!({ "nodes": nodes })), &w.ed)
            .await;
        assert_eq!(
            res.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{}",
            res.json()
        );
    }
    let res = app
        .request_bytes(
            Method::POST,
            &format!("/api/v1/documents/{id}/attachments?name=rack.png"),
            "image/png",
            b"not really a png".to_vec(),
            &[("cookie", &w.ed.cookie), ("x-csrf-token", &w.ed.csrf)],
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED);
    let picture = res.json()[0]["id"].as_str().map_or_else(
        || res.json()["id"].as_str().unwrap().to_owned(),
        str::to_owned,
    );
    let media = json!({ "nodes": [{ "id": "m", "kind": "media", "x": 0, "y": 0,
                                    "width": 50, "height": 60, "attachment": picture }] });
    let res = app.send(Method::PUT, &canvas, Some(media), &w.ed).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());

    // Written documents hold no nodes.
    let doc = create_document(&w, "Notes", &w.ed).await;
    let res = app
        .send(
            Method::PUT,
            &format!("/api/v1/documents/{}/canvas", doc["id"].as_str().unwrap()),
            Some(json!({ "nodes": [] })),
            &w.ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn access_hides_documents_everywhere(pool: PgPool) {
    let w = world(pool).await;
    let app = &w.app;
    let doc = create_document(&w, "Secret plan", &w.ed).await;
    let id = doc["id"].as_str().unwrap().to_owned();
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/documents/{id}"),
            Some(json!({ "access": "private" })),
            &w.ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    assert_eq!(res.json()["access"], "private");

    let names = |v: &Value, key: &str| -> Vec<String> {
        v[key]
            .as_array()
            .or_else(|| v.as_array())
            .unwrap()
            .iter()
            .map(|d| d["name"].as_str().unwrap().to_owned())
            .collect()
    };
    let list = format!("/api/v1/organizations/{}/documents", w.org);
    let items = format!("/api/v1/organizations/{}/items", w.org);
    assert!(names(&app.get_as(&list, &w.ro).await.1, "documents").is_empty());
    assert!(names(&app.get_as(&items, &w.ro).await.1, "").is_empty());
    for path in ["", "/content", "/revisions", "/access", "/passwords"] {
        let (status, _) = app
            .get_as(&format!("/api/v1/documents/{id}{path}"), &w.ro)
            .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
    // Its creator and administrators still see it.
    assert_eq!(
        names(&app.get_as(&list, &w.ed).await.1, "documents"),
        ["Secret plan"]
    );
    assert_eq!(
        names(&app.get_as(&list, &w.ann).await.1, "documents"),
        ["Secret plan"]
    );
    assert_eq!(
        names(&app.get_as(&items, &w.ann).await.1, ""),
        ["Secret plan"]
    );

    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/documents/{id}"),
            Some(json!({ "access": "specific", "access_user_ids": [w.ro_id] })),
            &w.ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let (status, a) = app
        .get_as(&format!("/api/v1/documents/{id}/access"), &w.ro)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(a["access"], "specific");
    assert_eq!(a["access_user_ids"], json!([w.ro_id]));
    assert_eq!(
        names(&app.get_as(&list, &w.ro).await.1, "documents"),
        ["Secret plan"]
    );

    let audited: Vec<Value> = sqlx::query_scalar(
        "select detail from audit_log where action = 'document.update' order by at, id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(audited.len(), 2);
    assert_eq!(audited[0]["access"]["to"]["level"], "private");
    assert_eq!(audited[1]["access"]["to"]["users"], json!([w.ro_id]));
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn documents_show_passwords_attachments_and_related_items(pool: PgPool) {
    let w = world(pool).await;
    let app = &w.app;
    let doc = create_document(&w, "Firewall", &w.ed).await;
    let id = doc["id"].as_str().unwrap().to_owned();
    let new_password =
        |name: &'static str, access: &'static str, document: Option<&str>, by: &'static str| {
            let w = &w;
            let document = document.map(str::to_owned);
            async move {
                let who = match by {
                    "ann" => &w.ann,
                    "ed" => &w.ed,
                    _ => &w.ro,
                };
                w.app
                    .send(
                        Method::POST,
                        &format!("/api/v1/organizations/{}/passwords", w.org),
                        Some(json!({ "name": name, "username": "admin", "password": "x",
                                 "access": access, "document_id": document })),
                        who,
                    )
                    .await
            }
        };
    let res = new_password("Firewall admin", "organization", None, "ann").await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    let shared = res.json()["id"].as_str().unwrap().to_owned();
    assert_eq!(res.json()["type"], "general");
    assert_eq!(res.json()["document_id"], Value::Null);

    // Passwords made in the document are embedded in it.
    let res = new_password("Firewall console", "organization", Some(&id), "ed").await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    let embedded = res.json()["id"].as_str().unwrap().to_owned();
    assert_eq!(res.json()["type"], "embedded");
    assert_eq!(res.json()["document_id"], id.as_str());
    assert_eq!(res.json()["folder_id"], Value::Null);
    let res = new_password("Ann's own", "private", Some(&id), "ann").await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    // A reader may not embed one; nor is an embedded password in a folder.
    assert_eq!(
        new_password("Nope", "organization", Some(&id), "ro")
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let res = w
        .app
        .send(
            Method::POST,
            &format!("/api/v1/organizations/{}/passwords", w.org),
            Some(json!({ "name": "Nope", "document_id": id,
                         "folder_id": "0192f0c4-0000-7000-8000-000000000001" })),
            &w.ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/passwords/{embedded}"),
            Some(json!({ "folder_id": "0192f0c4-0000-7000-8000-000000000001" })),
            &w.ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    let names = |v: Value| -> Vec<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap().to_owned())
            .collect()
    };
    let passwords = format!("/api/v1/documents/{id}/passwords");
    assert_eq!(
        names(app.get_as(&passwords, &w.ann).await.1),
        ["Firewall console", "Ann's own"]
    );
    assert_eq!(
        names(app.get_as(&passwords, &w.ro).await.1),
        ["Firewall console"]
    );
    // It is listed with the organization's passwords, and related to the document.
    let (_, list) = app
        .get_as(&format!("/api/v1/organizations/{}/passwords", w.org), &w.ro)
        .await;
    let console = list["passwords"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == embedded.as_str())
        .unwrap()
        .clone();
    assert_eq!(console["type"], "embedded");
    let (_, related) = app
        .get_as(
            &format!("/api/v1/passwords/{embedded}/related-items"),
            &w.ro,
        )
        .await;
    assert_eq!(related[0]["item_type"], "document");
    assert_eq!(related[0]["name"], "Firewall");
    // Archived, it leaves the document.
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{embedded}/archive"),
            None,
            &w.ed,
        )
        .await;
    assert!(res.status.is_success(), "{}", res.json());
    assert_eq!(
        names(app.get_as(&passwords, &w.ro).await.1),
        Vec::<String>::new()
    );
    let audited: Value = sqlx::query_scalar(
        "select detail from audit_log where action = 'password.create' and resource_id = $1",
    )
    .bind(uuid::Uuid::parse_str(&embedded).unwrap())
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(audited["document_id"], id.as_str());

    // Attachments.
    let res = app
        .request_bytes(
            Method::POST,
            &format!("/api/v1/documents/{id}/attachments?name=diagram.png"),
            "image/png",
            b"not really a png".to_vec(),
            &[("cookie", &w.ed.cookie), ("x-csrf-token", &w.ed.csrf)],
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED);
    let (status, list) = app
        .get_as(&format!("/api/v1/documents/{id}/attachments"), &w.ro)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list[0]["name"], "diagram.png");

    // Related items show on both ends, as each reader may see them.
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/documents/{id}/related-items"),
            Some(json!({ "item_type": "password", "item_id": shared })),
            &w.ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    assert_eq!(res.json()["name"], "Firewall admin");
    let (_, related) = app
        .get_as(&format!("/api/v1/passwords/{shared}/related-items"), &w.ro)
        .await;
    assert_eq!(related[0]["item_type"], "document");
    assert_eq!(related[0]["name"], "Firewall");
    app.send(
        Method::PATCH,
        &format!("/api/v1/documents/{id}"),
        Some(json!({ "access": "private" })),
        &w.ed,
    )
    .await;
    let (_, related) = app
        .get_as(&format!("/api/v1/passwords/{shared}/related-items"), &w.ro)
        .await;
    assert_eq!(related, json!([]));
}
