// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The organization sidebar: the instance's default layout, an organization's
//! own in its place, and who may change them.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::TestApp;
use serde_json::{Value, json};
use sqlx::PgPool;

const PW: &str = "correct horse battery staple";

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn a_default_layout_that_organizations_may_replace(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_named_user("ann@example.com", PW, model::Role::Admin, "Ann", "Admin")
        .await;
    app.create_named_user("ed@example.com", PW, model::Role::Editor, "Ed", "Editor")
        .await;
    let ann = app.login("ann@example.com", PW).await;
    let ed = app.login("ed@example.com", PW).await;
    let mut orgs = Vec::new();
    for name in ["Acme", "Globex"] {
        let res = app
            .send(
                Method::POST,
                "/api/v1/organizations",
                Some(json!({ "name": name })),
                &ann,
            )
            .await;
        assert_eq!(res.status, StatusCode::CREATED);
        orgs.push(res.json()["short_id"].as_i64().unwrap());
    }
    let (acme, globex) = (orgs[0], orgs[1]);
    let sidebar = |org: i64| format!("/api/v1/organizations/{org}/sidebar");

    // At first every organization shows the built-in default.
    let (status, shown) = app.get_as(&sidebar(acme), &ed).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(shown["customized"], false);
    assert_eq!(shown["groups"][0]["title"], "Primary");
    assert_eq!(
        shown["groups"][0]["items"],
        json!([
            "contacts",
            "locations",
            "passwords",
            "documents",
            "vendors",
            "configurations"
        ])
    );

    // Only those who manage settings change it.
    let layout = json!({ "groups": [
        { "title": " Core ", "items": ["passwords", "documents"] },
        { "title": "People", "items": ["contacts"] },
    ] });
    let res = app
        .send(
            Method::PUT,
            "/api/v1/settings/organization-sidebar",
            Some(layout.clone()),
            &ed,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = app
        .send(
            Method::PUT,
            "/api/v1/settings/organization-sidebar",
            Some(layout),
            &ann,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    assert_eq!(res.json()["groups"][0]["title"], "Core");
    let (_, shown) = app.get_as(&sidebar(globex), &ed).await;
    assert_eq!(shown["groups"][1]["items"], json!(["contacts"]));
    assert_eq!(shown["customized"], false);

    // A page under two headers, or a nameless header, is refused.
    for bad in [
        json!({ "groups": [{ "title": "A", "items": ["contacts"] },
                           { "title": "B", "items": ["contacts"] }] }),
        json!({ "groups": [{ "title": " ", "items": [] }] }),
        json!({ "groups": [{ "title": "A", "items": ["nonsense"] }] }),
    ] {
        let res = app
            .send(
                Method::PUT,
                "/api/v1/settings/organization-sidebar",
                Some(bad),
                &ann,
            )
            .await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    }

    // Acme gets its own; Globex keeps the default.
    let own = json!({ "groups": [{ "title": "Everything", "items": ["vendors", "passwords"] }] });
    let res = app
        .send(Method::PUT, &sidebar(acme), Some(own.clone()), &ed)
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = app.send(Method::PUT, &sidebar(acme), Some(own), &ann).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    assert_eq!(res.json()["customized"], true);
    let (_, shown) = app.get_as(&sidebar(acme), &ed).await;
    assert_eq!(shown["groups"][0]["items"], json!(["vendors", "passwords"]));
    let (_, shown) = app.get_as(&sidebar(globex), &ed).await;
    assert_eq!(shown["groups"][0]["title"], "Core");

    // Back on the default.
    let res = app.send(Method::DELETE, &sidebar(acme), None, &ann).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let (_, shown) = app.get_as(&sidebar(acme), &ed).await;
    assert_eq!(shown["customized"], false);
    assert_eq!(shown["groups"][0]["title"], "Core");
    // Again: nothing changes, nothing is recorded.
    let res = app.send(Method::DELETE, &sidebar(acme), None, &ann).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);

    let audited: Vec<(String, Value)> = sqlx::query_as(
        "select action, detail from audit_log
         where action in ('settings.update', 'organization.sidebar_update',
                          'organization.sidebar_reset')
         order by at, id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    let actions: Vec<&str> = audited.iter().map(|(a, _)| a.as_str()).collect();
    assert_eq!(
        actions,
        [
            "settings.update",
            "organization.sidebar_update",
            "organization.sidebar_reset"
        ]
    );
    assert_eq!(audited[0].1["key"], "organization_sidebar");
    assert_eq!(audited[1].1["from"], Value::Null);
}
