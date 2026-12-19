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
            "document_folder.update",
            "document_folder.delete",
        ]
    );
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn folders_nest_for_documents_and_passwords(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("ann@example.com", PW, model::Role::Admin)
        .await;
    let ann = app.login("ann@example.com", PW).await;
    let org = app
        .send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({ "name": "Acme" })),
            &ann,
        )
        .await
        .json()["short_id"]
        .as_i64()
        .unwrap();
    for (kind, items) in [("document", "documents"), ("password", "passwords")] {
        let new_folder = |name: &str, parent: Value| {
            let app = &app;
            let s = ann.clone();
            let path = format!("/api/v1/organizations/{org}/{kind}-folders");
            let body = json!({ "name": name, "parent_id": parent });
            async move { app.send(Method::POST, &path, Some(body), &s).await }
        };
        let res = new_folder("Network", Value::Null).await;
        assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
        let network = res.json()["id"].clone();
        let res = new_folder("VPNs", network.clone()).await;
        assert_eq!(res.json()["parent_id"], network);
        let vpns = res.json()["id"].clone();
        // The same name is fine elsewhere, not beside itself.
        assert_eq!(
            new_folder("VPNs", Value::Null).await.status,
            StatusCode::CREATED
        );
        assert_eq!(
            new_folder("vpns", network.clone()).await.status,
            StatusCode::CONFLICT
        );

        // Not into itself or a folder inside it.
        let folder_path = |id: &Value| format!("/api/v1/{kind}-folders/{}", id.as_str().unwrap());
        let res = app
            .send(
                Method::PATCH,
                &folder_path(&network),
                Some(json!({ "parent_id": vpns })),
                &ann,
            )
            .await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{kind}");
        // Out to the top level, where a "VPNs" already is.
        let res = app
            .send(
                Method::PATCH,
                &folder_path(&vpns),
                Some(json!({ "parent_id": null })),
                &ann,
            )
            .await;
        assert_eq!(res.status, StatusCode::CONFLICT, "{kind}");
        let res = app
            .send(
                Method::PATCH,
                &folder_path(&vpns),
                Some(json!({ "name": "Tunnels", "parent_id": null })),
                &ann,
            )
            .await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.json());
        assert_eq!(res.json()["parent_id"], Value::Null);
        assert_eq!(res.json()["name"], "Tunnels");
        let res = app
            .send(
                Method::PATCH,
                &folder_path(&vpns),
                Some(json!({ "parent_id": network })),
                &ann,
            )
            .await;
        assert_eq!(res.json()["parent_id"], network);

        // Deleting Network moves Tunnels up to the top level.
        let res = app
            .send(Method::DELETE, &folder_path(&network), None, &ann)
            .await;
        assert_eq!(res.status, StatusCode::NO_CONTENT);
        let list = app
            .send(
                Method::GET,
                &format!("/api/v1/organizations/{org}/{items}"),
                None,
                &ann,
            )
            .await
            .json();
        let tunnels = list["folders"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["id"] == vpns)
            .unwrap();
        assert_eq!(tunnels["parent_id"], Value::Null);
    }
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn document_statuses_are_an_admin_list_documents_show(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("ann@example.com", PW, model::Role::Admin)
        .await;
    app.create_user("ed@example.com", PW, model::Role::Editor)
        .await;
    let ann = app.login("ann@example.com", PW).await;
    let ed = app.login("ed@example.com", PW).await;

    let res = app
        .send(Method::GET, "/api/v1/document-statuses", None, &ann)
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let names: Vec<_> = res
        .json()
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].clone())
        .collect();
    assert_eq!(names, ["Complete", "Draft", "Needs Revision", "Unverified"]);
    let res = app
        .send(Method::GET, "/api/v1/document-statuses", None, &ed)
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    let res = app
        .send(
            Method::POST,
            "/api/v1/document-statuses",
            Some(json!({ "name": "Audit Due", "color": "#ff0000" })),
            &ann,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let res = app
        .send(
            Method::POST,
            "/api/v1/document-statuses",
            Some(json!({ "name": "Audit Due", "color": "violet" })),
            &ann,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    let audit_due = res.json()["id"].clone();

    let org = app
        .send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({ "name": "Acme" })),
            &ann,
        )
        .await
        .json()["short_id"]
        .as_i64()
        .unwrap();
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/organizations/{org}/documents"),
            Some(json!({ "name": "Runbook", "status_id": audit_due })),
            &ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    assert_eq!(res.json()["status"]["name"], "Audit Due");
    assert_eq!(res.json()["status"]["color"], "violet");
    let doc = res.json()["id"].as_str().unwrap().to_owned();

    // Recoloring shows on the document; the list offers every status.
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/document-statuses/{}", audit_due.as_str().unwrap()),
            Some(json!({ "color": "red" })),
            &ann,
        )
        .await;
    assert_eq!(res.json()["document_count"], 1);
    let list = app
        .send(
            Method::GET,
            &format!("/api/v1/organizations/{org}/documents"),
            None,
            &ed,
        )
        .await
        .json();
    assert_eq!(list["documents"][0]["status"]["color"], "red");
    assert_eq!(list["statuses"].as_array().unwrap().len(), 5);

    // Changing the status is a change to the document.
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/documents/{doc}"),
            Some(json!({ "status_id": null })),
            &ed,
        )
        .await;
    assert_eq!(res.json()["status"], Value::Null);
    assert_ne!(res.json()["updated_at"], Value::Null);

    // An archived status is no longer offered, and cannot be given.
    let res = app
        .send(
            Method::POST,
            &format!(
                "/api/v1/document-statuses/{}/archive",
                audit_due.as_str().unwrap()
            ),
            None,
            &ann,
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/documents/{doc}"),
            Some(json!({ "status_id": audit_due })),
            &ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn canvases_are_documents_of_their_own_kind(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("ann@example.com", PW, model::Role::Admin)
        .await;
    let ann = app.login("ann@example.com", PW).await;
    let org = app
        .send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({ "name": "Acme" })),
            &ann,
        )
        .await
        .json()["short_id"]
        .as_i64()
        .unwrap();
    let base = format!("/api/v1/organizations/{org}/documents");
    let res = app
        .send(
            Method::POST,
            &base,
            Some(json!({ "name": "Untitled Canvas", "kind": "canvas" })),
            &ann,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    assert_eq!(res.json()["kind"], "canvas");
    let short = res.json()["short_id"].as_i64().unwrap();
    let res = app
        .send(Method::POST, &base, Some(json!({ "name": "Notes" })), &ann)
        .await;
    assert_eq!(res.json()["kind"], "document");
    let res = app
        .send(
            Method::POST,
            &base,
            Some(json!({ "name": "X", "kind": "spreadsheet" })),
            &ann,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let res = app
        .send(
            Method::GET,
            &format!("/api/v1/documents/{short}"),
            None,
            &ann,
        )
        .await;
    assert_eq!(res.json()["kind"], "canvas");
    assert_eq!(res.json()["name"], "Untitled Canvas");
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn pdf_and_text_files_upload_as_documents(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("ann@example.com", PW, model::Role::Admin)
        .await;
    let ann = app.login("ann@example.com", PW).await;
    let org = app
        .send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({ "name": "Acme" })),
            &ann,
        )
        .await
        .json()["short_id"]
        .as_i64()
        .unwrap();
    let manuals = app
        .send(
            Method::POST,
            &format!("/api/v1/organizations/{org}/document-folders"),
            Some(json!({ "name": "Manuals" })),
            &ann,
        )
        .await
        .json();
    // Folders have a nine-digit id for addresses, as documents do.
    let short = manuals["short_id"].as_i64().unwrap();
    assert!((100_000_000..1_000_000_000).contains(&short));
    let folder = manuals["id"].as_str().unwrap().to_owned();
    let upload = |name: String, data: Vec<u8>| {
        let app = &app;
        let ann = &ann;
        async move {
            app.request_bytes(
                Method::POST,
                &format!("/api/v1/organizations/{org}/documents/upload?{name}"),
                "application/octet-stream",
                data,
                &[("cookie", &ann.cookie), ("x-csrf-token", &ann.csrf)],
            )
            .await
        }
    };

    let pdf = b"%PDF-1.7\n%fake\n".to_vec();
    let res = upload(
        format!("name=Switch%20Manual.pdf&folder_id={folder}"),
        pdf.clone(),
    )
    .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    let doc = res.json();
    assert_eq!(doc["kind"], "file");
    assert_eq!(doc["name"], "Switch Manual");
    assert_eq!(doc["folder_id"], folder.as_str());
    assert_eq!(doc["file"]["file_type"], "pdf");
    assert_eq!(doc["file"]["name"], "Switch Manual.pdf");
    assert_eq!(doc["file"]["size"], pdf.len());
    let url = doc["file"]["url"].as_str().unwrap().to_owned();
    let res = app
        .request(Method::GET, &url, None, &[("cookie", &ann.cookie)])
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body, pdf);

    let text = "hello\n\tworld — ünïcode\n".as_bytes().to_vec();
    let res = upload("name=notes.txt".to_owned(), text.clone()).await;
    assert_eq!(res.status, StatusCode::CREATED);
    let notes = res.json();
    assert_eq!(notes["file"]["file_type"], "text");
    let short = notes["short_id"].as_i64().unwrap();
    let res = app
        .request(
            Method::GET,
            &format!("/api/v1/documents/{short}/file"),
            None,
            &[("cookie", &ann.cookie)],
        )
        .await;
    assert_eq!(res.body, text);

    // The list shows them as files.
    let list = app
        .send(
            Method::GET,
            &format!("/api/v1/organizations/{org}/documents"),
            None,
            &ann,
        )
        .await
        .json();
    let kinds: Vec<&str> = list["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["file"]["file_type"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["text", "pdf"]);

    // Only PDF and text files, and text files only so large.
    let res = upload("name=photo.png".to_owned(), vec![1]).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let res = upload(
        "name=big.txt".to_owned(),
        vec![b'x'; usize::try_from(model::MAX_TEXT_FILE_BYTES).unwrap() + 1],
    )
    .await;
    assert_eq!(res.status, StatusCode::PAYLOAD_TOO_LARGE);
    let res = upload(
        format!("name=a.pdf&folder_id={}", uuid::Uuid::now_v7()),
        pdf.clone(),
    )
    .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    // A file is made only by uploading one.
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/organizations/{org}/documents"),
            Some(json!({ "name": "X", "kind": "file" })),
            &ann,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    // Other documents have no file.
    let canvas = app
        .send(
            Method::POST,
            &format!("/api/v1/organizations/{org}/documents"),
            Some(json!({ "name": "Map", "kind": "canvas" })),
            &ann,
        )
        .await
        .json();
    assert_eq!(canvas["file"], Value::Null);
    let res = app
        .request(
            Method::GET,
            &format!("/api/v1/documents/{}/file", canvas["id"].as_str().unwrap()),
            None,
            &[("cookie", &ann.cookie)],
        )
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    let actions = audit_actions(&app).await;
    assert!(actions.contains(&"document.file.read".to_owned()));
    // The sweep keeps document files, and nothing was left of refused ones.
    assert_eq!(app.state.attachments.sweep(&app.pool).await.unwrap(), 0);
    assert_eq!(
        std::fs::read_dir(app.state.attachments.dir())
            .unwrap()
            .count(),
        2
    );
    let _ = std::fs::remove_dir_all(app.state.attachments.dir());
}
