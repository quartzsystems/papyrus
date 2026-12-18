// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Organization details: types and statuses, the primary location, logos,
//! favorites, recents and searching.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::{Session, TestApp};
use serde_json::{Value, json};
use sqlx::PgPool;

const PW: &str = "correct horse battery staple";

async fn label(app: &TestApp, s: &Session, path: &str, name: &str) -> String {
    let (status, list) = {
        let res = app.send(Method::GET, path, None, s).await;
        (res.status, res.json())
    };
    assert_eq!(status, StatusCode::OK);
    list.as_array()
        .unwrap()
        .iter()
        .find(|l| l["name"] == name)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn details_location_logo_favorites_and_recents(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("admin@example.com", PW, model::Role::Admin)
        .await;
    let s = app.login("admin@example.com", PW).await;

    let client = label(&app, &s, "/api/v1/organization-types", "Client").await;
    let active = label(&app, &s, "/api/v1/organization-statuses", "Active").await;

    // New types and statuses; names are unique, whatever the case.
    let res = app
        .send(
            Method::POST,
            "/api/v1/organization-types",
            Some(json!({ "name": " Reseller " })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED);
    assert_eq!(res.json()["name"], "Reseller");
    let res = app
        .send(
            Method::POST,
            "/api/v1/organization-types",
            Some(json!({ "name": "client" })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.json()["code"], "name_taken");
    let res = app
        .send(
            Method::POST,
            "/api/v1/organization-statuses",
            Some(json!({ "name": "Onboarding" })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED);

    // Create with every detail.
    let res = app
        .send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({
                "name": "Acme",
                "type_id": client,
                "status_id": active,
                "description": "Widgets",
                "primary_location": {
                    "name": "Head office",
                    "address_1": "1 Main St",
                    "city": "Springfield",
                    "region": "IL",
                    "country": "us",
                },
            })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    let acme = res.json();
    assert_eq!(acme["type"]["name"], "Client");
    assert_eq!(acme["status"]["name"], "Active");
    assert_eq!(acme["description"], "Widgets");
    assert_eq!(acme["primary_location"]["country"], "US");
    assert_eq!(acme["logo_url"], Value::Null);
    assert_eq!(acme["favorite"], false);
    let id = acme["id"].as_str().unwrap().to_owned();
    let short_id = acme["short_id"].as_i64().unwrap();

    // Unknown type, bad location.
    let res = app
        .send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({ "name": "Nope", "type_id": uuid::Uuid::now_v7() })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let res = app
        .send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({ "name": "Nope", "primary_location": { "name": "HQ", "address_1": " " } })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    // By short id; update the location and clear the type.
    let res = app
        .send(
            Method::GET,
            &format!("/api/v1/organizations/{short_id}"),
            None,
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json()["id"], id.as_str());
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/organizations/{id}"),
            Some(json!({
                "type_id": null,
                "primary_location": { "name": "Head office", "address_1": "2 Main St" },
            })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    assert_eq!(res.json()["type"], Value::Null);
    assert_eq!(res.json()["status"]["name"], "Active");
    assert_eq!(res.json()["primary_location"]["address_1"], "2 Main St");
    assert_eq!(res.json()["primary_location"]["city"], "");

    // Logo.
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    png.extend_from_slice(&[0; 16]);
    let res = app
        .request_bytes(
            Method::PUT,
            &format!("/api/v1/organizations/{id}/logo"),
            "image/png",
            png.clone(),
            &[("cookie", &s.cookie), ("x-csrf-token", &s.csrf)],
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let logo_url = res.json()["logo_url"].as_str().unwrap().to_owned();
    let res = app
        .request(Method::GET, &logo_url, None, &[("cookie", &s.cookie)])
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body, png);
    let res = app
        .request_bytes(
            Method::PUT,
            &format!("/api/v1/organizations/{id}/logo"),
            "image/svg+xml",
            b"<svg/>".to_vec(),
            &[("cookie", &s.cookie), ("x-csrf-token", &s.csrf)],
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Favorites and recents.
    let res = app
        .send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({ "name": "Globex" })),
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED);
    let res = app
        .send(
            Method::PUT,
            &format!("/api/v1/organizations/{id}/favorite"),
            None,
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let shortcuts = app
        .send(Method::GET, "/api/v1/organizations/shortcuts", None, &s)
        .await
        .json();
    let names = |list: &Value| -> Vec<String> {
        list.as_array()
            .unwrap()
            .iter()
            .map(|o| o["name"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(names(&shortcuts["recents"]), ["Globex", "Acme"]);
    assert_eq!(names(&shortcuts["favorites"]), ["Acme"]);
    assert!(shortcuts["favorites"][0]["logo_url"].is_string());

    let page = app
        .send(Method::GET, "/api/v1/organizations?sort=favorite", None, &s)
        .await
        .json();
    assert_eq!(page["items"][0]["name"], "Acme");
    assert_eq!(page["items"][0]["favorite"], true);
    let page = app
        .send(Method::GET, "/api/v1/organizations?q=glob", None, &s)
        .await
        .json();
    assert_eq!(
        (page["matching"].clone(), page["total"].clone()),
        (json!(1), json!(2))
    );
    let res = app
        .send(
            Method::DELETE,
            &format!("/api/v1/organizations/{id}/favorite"),
            None,
            &s,
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);

    // Every change was audited.
    let rows = db::audit::for_resource(&app.pool, "organization", id.parse().unwrap())
        .await
        .unwrap();
    let actions: Vec<&str> = rows.iter().map(|r| r.action.as_str()).collect();
    assert_eq!(
        actions,
        [
            "organization.create",
            "organization.update",
            "organization.logo_set",
            "organization.favorite",
            "organization.unfavorite",
        ]
    );
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn read_only_users_cannot_add_types_but_can_favorite(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("admin@example.com", PW, model::Role::Admin)
        .await;
    app.create_user("reader@example.com", PW, model::Role::ReadOnly)
        .await;
    let admin = app.login("admin@example.com", PW).await;
    let reader = app.login("reader@example.com", PW).await;
    let id = app
        .send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({ "name": "Acme" })),
            &admin,
        )
        .await
        .json()["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let res = app
        .send(
            Method::POST,
            "/api/v1/organization-types",
            Some(json!({ "name": "Reseller" })),
            &reader,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = app
        .send(
            Method::PUT,
            &format!("/api/v1/organizations/{id}/favorite"),
            None,
            &reader,
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let page = app
        .send(Method::GET, "/api/v1/organizations", None, &reader)
        .await
        .json();
    assert_eq!(page["items"][0]["favorite"], true);
    // Favorites are each user's own.
    let page = app
        .send(Method::GET, "/api/v1/organizations", None, &admin)
        .await
        .json();
    assert_eq!(page["items"][0]["favorite"], false);
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn administrators_rename_and_archive_types(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_user("admin@example.com", PW, model::Role::Admin)
        .await;
    app.create_user("manager@example.com", PW, model::Role::Manager)
        .await;
    let admin = app.login("admin@example.com", PW).await;
    let manager = app.login("manager@example.com", PW).await;
    let vendor = label(&app, &admin, "/api/v1/organization-types", "Vendor").await;
    let inactive = label(&app, &admin, "/api/v1/organization-statuses", "Inactive").await;
    let org = app
        .send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({ "name": "Acme", "type_id": vendor, "status_id": inactive })),
            &admin,
        )
        .await
        .json();
    let org_id = org["id"].as_str().unwrap().to_owned();

    // Counts come with the list.
    let types = app
        .send(Method::GET, "/api/v1/organization-types", None, &admin)
        .await
        .json();
    let row = |list: &Value, name: &str| {
        list.as_array()
            .unwrap()
            .iter()
            .find(|l| l["name"] == name)
            .cloned()
    };
    assert_eq!(row(&types, "Vendor").unwrap()["organization_count"], 1);
    assert_eq!(row(&types, "Client").unwrap()["organization_count"], 0);

    // Only administrators rename and archive; managers may still add.
    let rename = |name: &str| Some(json!({ "name": name }));
    let path = format!("/api/v1/organization-types/{vendor}");
    let res = app
        .send(Method::PATCH, &path, rename("Supplier"), &manager)
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = app
        .send(Method::POST, &format!("{path}/archive"), None, &manager)
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    let res = app
        .send(Method::PATCH, &path, rename("partner"), &admin)
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    let res = app
        .send(Method::PATCH, &path, rename(" Supplier "), &admin)
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json()["name"], "Supplier");
    assert_eq!(res.json()["organization_count"], 1);
    let detail = app
        .send(
            Method::GET,
            &format!("/api/v1/organizations/{org_id}"),
            None,
            &admin,
        )
        .await
        .json();
    assert_eq!(detail["type"]["name"], "Supplier");

    // Archived: no longer listed or offered, but Acme keeps it.
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/organization-statuses/{inactive}/archive"),
            None,
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/organization-statuses/{inactive}/archive"),
            None,
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    let statuses = app
        .send(Method::GET, "/api/v1/organization-statuses", None, &admin)
        .await
        .json();
    assert!(row(&statuses, "Inactive").is_none());
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/organizations/{org_id}"),
            Some(json!({ "description": "Still inactive" })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json()["status"]["name"], "Inactive");
    let res = app
        .send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({ "name": "Globex", "status_id": inactive })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    let types = db::audit::for_resource(&app.pool, "organization_type", vendor.parse().unwrap())
        .await
        .unwrap();
    assert_eq!(types[0].action, "organization_type.rename");
    assert_eq!(types[0].detail["name"]["to"], "Supplier");
    let statuses =
        db::audit::for_resource(&app.pool, "organization_status", inactive.parse().unwrap())
            .await
            .unwrap();
    assert_eq!(statuses[0].action, "organization_status.archive");
}
