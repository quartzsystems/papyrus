// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! What a password page's sidebar shows: saved versions, attachments and
//! related items, and who may do what with them.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::{Session, TestApp, TestResponse};
use serde_json::{Value, json};
use sqlx::PgPool;

const PW: &str = "correct horse battery staple";
const OTP: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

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
    res.json()["id"].as_str().unwrap().to_owned()
}

async fn password(app: &TestApp, s: &Session, org: &str, body: Value) -> Value {
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/organizations/{org}/passwords"),
            Some(body),
            s,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    res.json()
}

async fn upload(app: &TestApp, s: &Session, id: &str, name: &str, data: Vec<u8>) -> TestResponse {
    app.request_bytes(
        Method::POST,
        &format!("/api/v1/passwords/{id}/attachments?name={name}"),
        "application/pdf",
        data,
        &[("cookie", &s.cookie), ("x-csrf-token", &s.csrf)],
    )
    .await
}

async fn audit_actions(app: &TestApp) -> Vec<String> {
    sqlx::query_scalar("select action from audit_log order by at, id")
        .fetch_all(&app.pool)
        .await
        .unwrap()
}

async fn editor(app: &TestApp, admin: &Session, email: &str, role: &str) -> Session {
    let res = app
        .send(
            Method::POST,
            "/api/v1/users",
            Some(json!({ "email": email, "first_name": "E", "role": role, "password": PW })),
            admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    app.first_login(email, PW).await
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn revisions_keep_and_restore_every_version(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_named_user("root@example.com", PW, model::Role::Admin, "Ada", "Root")
        .await;
    let s = app.login("root@example.com", PW).await;
    let org = organization(&app, &s, "Acme").await;
    let p = password(
        &app,
        &s,
        &org,
        json!({ "name": "Router", "password": "first-value", "notes": "old notes",
                "otp_secret": OTP }),
    )
    .await;
    let id = p["id"].as_str().unwrap().to_owned();
    let short = p["short_id"].as_i64().unwrap();

    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/passwords/{id}"),
            Some(
                json!({ "name": "Core Router", "password": "second-value", "notes": "new",
                         "otp_secret": "", "access": "private" }),
            ),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    // Saving without a change adds no version.
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/passwords/{id}"),
            Some(json!({ "name": "Core Router" })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);

    let (status, list) = app
        .get_as(&format!("/api/v1/passwords/{short}/revisions"), &s)
        .await;
    assert_eq!(status, StatusCode::OK);
    let list = list.as_array().unwrap().clone();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["live"], true);
    assert_eq!(list[1]["live"], false);
    assert_eq!(list[1]["created_by_name"], "Ada Root");
    let first = list[1]["version_id"].as_i64().unwrap();
    assert!((100_000_000..1_000_000_000).contains(&first));

    // The first version, as it was.
    let (status, old) = app
        .get_as(&format!("/api/v1/passwords/{id}/revisions/{first}"), &s)
        .await;
    assert_eq!(status, StatusCode::OK, "{old}");
    assert_eq!(old["revision"]["live"], false);
    assert_eq!(old["password"]["name"], "Router");
    assert_eq!(old["password"]["notes"], "old notes");
    assert_eq!(old["password"]["has_otp"], true);
    assert_eq!(old["password"]["access"], "organization");
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{id}/reveal?version_id={first}"),
            None,
            &s,
        )
        .await;
    assert_eq!(res.json()["password"], "first-value");
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{id}/otp?version_id={first}"),
            None,
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    // The live one has no code now.
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{id}/otp"),
            None,
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    let (status, _) = app
        .get_as(&format!("/api/v1/passwords/{id}/revisions/123456789"), &s)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Restoring it: the live password is that version again, saved as a new one.
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{id}/revisions/{first}/restore"),
            None,
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    let live = res.json();
    assert_eq!(live["name"], "Router");
    assert_eq!(live["notes"], "old notes");
    assert_eq!(live["has_otp"], true);
    assert_eq!(live["access"], "organization");
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{id}/reveal"),
            None,
            &s,
        )
        .await;
    assert_eq!(res.json()["password"], "first-value");
    let (_, list) = app
        .get_as(&format!("/api/v1/passwords/{id}/revisions"), &s)
        .await;
    assert_eq!(list.as_array().unwrap().len(), 3);
    let newest = list[0]["version_id"].as_i64().unwrap();
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{id}/revisions/{newest}/restore"),
            None,
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.json()["code"], "live");
    assert!(
        audit_actions(&app)
            .await
            .contains(&"password.restore_version".to_owned())
    );

    // Rotating the organization's key keeps old versions open.
    let mut tx = app.pool.begin().await.unwrap();
    db::rotation::rotate_organization_key(
        &mut tx,
        &app.state.organizations_key,
        model::OrganizationId::from_uuid(org.parse().unwrap()),
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    let second = list[1]["version_id"].as_i64().unwrap();
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{id}/reveal?version_id={second}"),
            None,
            &s,
        )
        .await;
    assert_eq!(res.json()["password"], "second-value");
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn attachments_are_sealed_and_come_back(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("root@example.com", PW, model::Role::Admin)
        .await;
    let s = app.login("root@example.com", PW).await;
    let org = organization(&app, &s, "Acme").await;
    let id = password(&app, &s, &org, json!({ "name": "VPN" })).await["id"]
        .as_str()
        .unwrap()
        .to_owned();

    // Over axum's 2 MB default body limit, which a streamed upload does not take.
    let data: Vec<u8> = (0..(3 * 1024 * 1024 + 300))
        .map(|i| (i % 253) as u8)
        .collect();
    let res = upload(&app, &s, &id, "C%3A%5Cdocs%5Cvpn%20guide.pdf", data.clone()).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    let a = res.json();
    assert_eq!(a["name"], "vpn guide.pdf");
    assert_eq!(a["size"], data.len());
    assert_eq!(a["content_type"], "application/pdf");
    let att = a["id"].as_str().unwrap().to_owned();

    // On disk it is not the file.
    let stored = std::fs::read(app.state.attachments.dir().join(&att)).unwrap();
    assert!(stored.len() > data.len());
    assert!(!stored.windows(64).any(|w| w == &data[1000..1064]));

    let (_, list) = app
        .get_as(&format!("/api/v1/passwords/{id}/attachments"), &s)
        .await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    let res = app
        .request(
            Method::GET,
            a["download_url"].as_str().unwrap(),
            None,
            &[("cookie", &s.cookie)],
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body, data);
    assert_eq!(res.content_type(), "application/octet-stream");
    let disposition = res.headers["content-disposition"].to_str().unwrap();
    assert!(disposition.starts_with("attachment;"), "{disposition}");
    assert!(disposition.contains("filename*=UTF-8''vpn%20guide.pdf"));

    // Too large, and no name, are refused before anything is kept.
    let res = app
        .request_bytes(
            Method::POST,
            &format!("/api/v1/passwords/{id}/attachments?name=big.bin"),
            "application/octet-stream",
            Vec::new(),
            &[
                ("cookie", &s.cookie),
                ("x-csrf-token", &s.csrf),
                ("content-length", "600000000"),
            ],
        )
        .await;
    assert_eq!(res.status, StatusCode::PAYLOAD_TOO_LARGE);
    let res = upload(&app, &s, &id, "%2F", vec![1]).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    // An empty file is a file.
    let res = upload(&app, &s, &id, "empty.txt", Vec::new()).await;
    assert_eq!(res.status, StatusCode::CREATED);
    let empty = res.json()["id"].as_str().unwrap().to_owned();
    let res = app
        .request(
            Method::GET,
            &format!("/api/v1/attachments/{empty}/download"),
            None,
            &[("cookie", &s.cookie)],
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert!(res.body.is_empty());

    // Archived passwords take no new files.
    app.send(
        Method::POST,
        &format!("/api/v1/passwords/{id}/archive"),
        None,
        &s,
    )
    .await;
    let res = upload(&app, &s, &id, "late.txt", vec![1]).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    app.send(
        Method::POST,
        &format!("/api/v1/passwords/{id}/restore"),
        None,
        &s,
    )
    .await;

    // Rotating the organization's key keeps files open.
    let mut tx = app.pool.begin().await.unwrap();
    db::rotation::rotate_organization_key(
        &mut tx,
        &app.state.organizations_key,
        model::OrganizationId::from_uuid(org.parse().unwrap()),
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    let res = app
        .request(
            Method::GET,
            &format!("/api/v1/attachments/{att}/download"),
            None,
            &[("cookie", &s.cookie)],
        )
        .await;
    assert_eq!(res.body, data);

    let res = app
        .send(
            Method::DELETE,
            &format!("/api/v1/attachments/{att}"),
            None,
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert!(!app.state.attachments.dir().join(&att).exists());
    let actions = audit_actions(&app).await;
    for action in [
        "attachment.create",
        "attachment.download",
        "attachment.delete",
    ] {
        assert!(actions.contains(&action.to_owned()), "{action}");
    }

    // A file nothing refers to is swept away.
    let stray = uuid::Uuid::now_v7();
    std::fs::write(app.state.attachments.dir().join(stray.to_string()), b"x").unwrap();
    assert_eq!(app.state.attachments.sweep(&app.pool).await.unwrap(), 1);
    assert!(app.state.attachments.dir().join(&empty).exists());
    let _ = std::fs::remove_dir_all(app.state.attachments.dir());
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn attachments_and_links_follow_who_may_do_what(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("root@example.com", PW, model::Role::Admin)
        .await;
    let admin = app.login("root@example.com", PW).await;
    let org = organization(&app, &admin, "Acme").await;
    let other_org = organization(&app, &admin, "Globex").await;
    let a = password(&app, &admin, &org, json!({ "name": "A" })).await;
    let b = password(
        &app,
        &admin,
        &org,
        json!({ "name": "B", "category": "Network" }),
    )
    .await;
    let hidden = password(
        &app,
        &admin,
        &org,
        json!({ "name": "Hidden", "access": "private" }),
    )
    .await;
    let elsewhere = password(&app, &admin, &other_org, json!({ "name": "Elsewhere" })).await;
    let a_id = a["id"].as_str().unwrap().to_owned();
    let b_id = b["id"].as_str().unwrap().to_owned();

    // Linking A to B shows on both, once.
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{a_id}/related-items"),
            Some(json!({ "item_type": "password", "item_id": b_id })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    assert_eq!(res.json()["name"], "B");
    assert_eq!(res.json()["detail"], "Network");
    let link = res.json()["id"].as_str().unwrap().to_owned();
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{b_id}/related-items"),
            Some(json!({ "item_type": "password", "item_id": a_id })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    let (_, from_b) = app
        .get_as(&format!("/api/v1/passwords/{b_id}/related-items"), &admin)
        .await;
    assert_eq!(from_b[0]["name"], "A");
    for (target, status) in [
        (a_id.clone(), StatusCode::UNPROCESSABLE_ENTITY),
        (
            elsewhere["id"].as_str().unwrap().to_owned(),
            StatusCode::NOT_FOUND,
        ),
        (uuid::Uuid::now_v7().to_string(), StatusCode::NOT_FOUND),
    ] {
        let res = app
            .send(
                Method::POST,
                &format!("/api/v1/passwords/{a_id}/related-items"),
                Some(json!({ "item_type": "password", "item_id": target })),
                &admin,
            )
            .await;
        assert_eq!(res.status, status, "{}", res.json());
    }
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{a_id}/related-items"),
            Some(json!({ "item_type": "password", "item_id": hidden["id"] })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED);

    // A reader sees links to what they may see, downloads, and changes nothing.
    let reader = editor(&app, &admin, "ro@example.com", "read_only").await;
    let (_, links) = app
        .get_as(&format!("/api/v1/passwords/{a_id}/related-items"), &reader)
        .await;
    let names: Vec<&str> = links
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["B"]);
    let res = upload(&app, &admin, &a_id, "a.txt", b"hello".to_vec()).await;
    let att = res.json()["id"].as_str().unwrap().to_owned();
    let res = app
        .request(
            Method::GET,
            &format!("/api/v1/attachments/{att}/download"),
            None,
            &[("cookie", &reader.cookie)],
        )
        .await;
    assert_eq!(res.body, b"hello");
    assert_eq!(
        upload(&app, &reader, &a_id, "x.txt", vec![1]).await.status,
        StatusCode::FORBIDDEN
    );
    for (method, path) in [
        (Method::DELETE, format!("/api/v1/attachments/{att}")),
        (Method::DELETE, format!("/api/v1/related-items/{link}")),
    ] {
        let res = app.send(method, &path, None, &reader).await;
        assert_eq!(res.status, StatusCode::FORBIDDEN, "{path}");
    }

    // Someone outside the organization finds none of it.
    let res = app
        .send(
            Method::POST,
            "/api/v1/users",
            Some(
                json!({ "email": "out@example.com", "first_name": "O", "role": "editor",
                         "all_organizations": false, "organization_ids": [other_org],
                         "password": PW }),
            ),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    let outsider = app.first_login("out@example.com", PW).await;
    for path in [
        format!("/api/v1/passwords/{a_id}/attachments"),
        format!("/api/v1/passwords/{a_id}/related-items"),
        format!("/api/v1/passwords/{a_id}/revisions"),
        format!("/api/v1/attachments/{att}/download"),
    ] {
        let (status, _) = app.get_as(&path, &outsider).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
    let res = app
        .send(
            Method::DELETE,
            &format!("/api/v1/related-items/{link}"),
            None,
            &outsider,
        )
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    // Locations are items of the organization too.
    let location = uuid::Uuid::now_v7();
    sqlx::query(
        "insert into organization_locations (id, organization_id, name, address_1, city)
         values ($1, $2, 'Head Office', '1 Main St', 'Springfield')",
    )
    .bind(location)
    .bind(org.parse::<uuid::Uuid>().unwrap())
    .execute(&app.pool)
    .await
    .unwrap();
    let (status, items) = app
        .get_as(&format!("/api/v1/organizations/{org}/items"), &reader)
        .await;
    assert_eq!(status, StatusCode::OK);
    let kinds: Vec<(&str, &str)> = items
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            (
                i["item_type"].as_str().unwrap(),
                i["name"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        kinds,
        [
            ("password", "A"),
            ("password", "B"),
            ("location", "Head Office")
        ]
    );
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/passwords/{a_id}/related-items"),
            Some(json!({ "item_type": "location", "item_id": location })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    assert_eq!(res.json()["short_id"], Value::Null);
    assert_eq!(res.json()["detail"], "Springfield");
    let (status, _) = app
        .get_as(&format!("/api/v1/organizations/{other_org}/items"), &reader)
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = app
        .get_as(&format!("/api/v1/organizations/{org}/items"), &outsider)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // The admin unlinks them, from either side.
    let res = app
        .send(
            Method::DELETE,
            &format!("/api/v1/related-items/{link}"),
            None,
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let (_, from_b) = app
        .get_as(&format!("/api/v1/passwords/{b_id}/related-items"), &admin)
        .await;
    assert!(from_b.as_array().unwrap().is_empty());
    let actions = audit_actions(&app).await;
    assert!(actions.contains(&"related_item.add".to_owned()));
    assert!(actions.contains(&"related_item.remove".to_owned()));
    let _ = std::fs::remove_dir_all(app.state.attachments.dir());
}
