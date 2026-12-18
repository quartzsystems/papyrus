// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::{Session, TestApp};
use serde_json::{Value, json};
use sqlx::PgPool;

const PW: &str = "correct horse battery staple";

async fn signed_in(app: &TestApp, email: &str, role: model::Role) -> (model::User, Session) {
    let user = app.create_user(email, PW, role).await;
    let s = app.login(email, PW).await;
    (user, s)
}

async fn new_org(app: &TestApp, s: &Session, name: &str) -> String {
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

fn org_names(page: &Value) -> Vec<String> {
    page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["name"].as_str().unwrap().to_owned())
        .collect()
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn roles_list_built_in_and_custom_ones(pool: PgPool) {
    let app = TestApp::new(pool);
    let (_, admin) = signed_in(&app, "ada@example.com", model::Role::Admin).await;

    let roles = app
        .send(Method::GET, "/api/v1/roles", None, &admin)
        .await
        .json();
    let built_in: Vec<_> = roles["built_in"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["role"].as_str().unwrap().to_owned(),
                r["user_count"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        built_in,
        [
            ("admin".to_owned(), 1),
            ("manager".to_owned(), 0),
            ("editor".to_owned(), 0),
            ("creator".to_owned(), 0),
            ("read_only".to_owned(), 0),
        ]
    );
    assert_eq!(roles["built_in"][4]["permissions"], json!([]));

    // Administrator-only permissions cannot go into a custom role.
    let res = app
        .send(
            Method::POST,
            "/api/v1/roles",
            Some(json!({ "name": "Help desk", "permissions": ["roles.manage"] })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    let res = app
        .send(
            Method::POST,
            "/api/v1/roles",
            Some(json!({
                "name": "Help desk",
                "description": "First line",
                "permissions": ["users.manage", "documentation.create"],
            })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    let role = res.json();
    assert_eq!(
        role["permissions"],
        json!(["documentation.create", "users.manage"])
    );
    let role_id = role["id"].as_str().unwrap().to_owned();

    let res = app
        .send(
            Method::POST,
            "/api/v1/roles",
            Some(json!({ "name": "help DESK", "permissions": [] })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.json()["code"], "name_taken");

    // A user with the custom role gets exactly its permissions.
    let res = app
        .send(
            Method::POST,
            "/api/v1/users",
            Some(json!({
                "email": "h@example.com", "first_name": "H", "role": "custom",
                "custom_role_id": role_id, "password": PW,
            })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    assert_eq!(res.json()["custom_role_id"], json!(role_id));
    // Created through the API: a temporary password, replaced at once.
    let h = app.first_login("h@example.com", PW).await;
    let me = app.send(Method::GET, "/api/v1/me", None, &h).await.json();
    assert_eq!(
        me["permissions"],
        json!(["documentation.create", "users.manage"])
    );
    assert_eq!(me["user"]["role"], "custom");
    // Managing users, but not roles, and no administrators.
    assert_eq!(
        app.send(Method::GET, "/api/v1/users", None, &h)
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        app.send(
            Method::POST,
            "/api/v1/roles",
            Some(json!({ "name": "Mine", "permissions": [] })),
            &h
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    let res = app
        .send(
            Method::POST,
            "/api/v1/users",
            Some(json!({
                "email": "boss@example.com", "first_name": "B", "role": "admin", "password": PW,
            })),
            &h,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    // Changing the role changes the user's permissions at once.
    let res = app
        .send(
            Method::PUT,
            &format!("/api/v1/roles/{role_id}"),
            Some(json!({ "name": "Help desk", "permissions": ["activity_logs.view"] })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    assert_eq!(res.json()["user_count"], 1);
    let me = app.send(Method::GET, "/api/v1/me", None, &h).await.json();
    assert_eq!(me["permissions"], json!(["activity_logs.view"]));

    // Deleting it moves its users to the replacement.
    let res = app
        .send(
            Method::DELETE,
            &format!("/api/v1/roles/{role_id}?replacement=admin"),
            None,
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let res = app
        .send(
            Method::DELETE,
            &format!("/api/v1/roles/{role_id}?replacement=creator"),
            None,
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let me = app.send(Method::GET, "/api/v1/me", None, &h).await.json();
    assert_eq!(me["user"]["role"], "creator");
    assert_eq!(me["user"]["custom_role_id"], Value::Null);
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn organization_access_comes_from_the_user_and_groups(pool: PgPool) {
    let app = TestApp::new(pool);
    let (_, admin) = signed_in(&app, "ada@example.com", model::Role::Admin).await;
    let acme = new_org(&app, &admin, "Acme").await;
    let globex = new_org(&app, &admin, "Globex").await;
    let (editor, e) = signed_in(&app, "e@example.com", model::Role::Editor).await;
    let editor_url = format!("/api/v1/users/{}", editor.id);

    // Everyone starts with every organization.
    let page = app
        .send(Method::GET, "/api/v1/organizations", None, &e)
        .await
        .json();
    assert_eq!(org_names(&page), ["Acme", "Globex"]);

    // Limited to Acme: Globex disappears, and no new organizations.
    let res = app
        .send(
            Method::PATCH,
            &editor_url,
            Some(json!({ "all_organizations": false, "organization_ids": [acme] })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    let page = app
        .send(Method::GET, "/api/v1/organizations", None, &e)
        .await
        .json();
    assert_eq!(org_names(&page), ["Acme"]);
    let globex_url = format!("/api/v1/organizations/{globex}");
    // Not hers: it does not exist for her.
    assert_eq!(
        app.send(Method::GET, &globex_url, None, &e).await.status,
        StatusCode::NOT_FOUND
    );
    let res = app
        .send(
            Method::POST,
            "/api/v1/organizations",
            Some(json!({ "name": "Initech" })),
            &e,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let me = app.send(Method::GET, "/api/v1/me", None, &e).await.json();
    assert_eq!(me["all_organizations"], false);

    // A group gives Globex, and every organization created from now on.
    let res = app
        .send(
            Method::POST,
            "/api/v1/groups",
            Some(json!({
                "name": "Tier 1",
                "auto_add_organizations": true,
                "member_ids": [editor.id],
                "organization_ids": [globex],
            })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    let group = res.json();
    assert_eq!(group["member_ids"], json!([editor.id]));
    let initech = new_org(&app, &admin, "Initech").await;
    let page = app
        .send(Method::GET, "/api/v1/organizations", None, &e)
        .await
        .json();
    assert_eq!(org_names(&page), ["Acme", "Globex", "Initech"]);
    let users = app
        .send(Method::GET, "/api/v1/users", None, &admin)
        .await
        .json();
    let listed = users
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["email"] == "e@example.com")
        .unwrap();
    assert_eq!(listed["group_ids"], json!([group["id"]]));
    assert_eq!(listed["organization_ids"], json!([acme]));

    // Deleting the group takes its organizations away again.
    let res = app
        .send(
            Method::DELETE,
            &format!("/api/v1/groups/{}", group["id"].as_str().unwrap()),
            None,
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let page = app
        .send(Method::GET, "/api/v1/organizations", None, &e)
        .await
        .json();
    assert_eq!(org_names(&page), ["Acme"]);
    assert_eq!(
        app.send(
            Method::GET,
            &format!("/api/v1/organizations/{initech}"),
            None,
            &e
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn managers_cannot_grant_more_than_they_have(pool: PgPool) {
    let app = TestApp::new(pool);
    let (_, admin) = signed_in(&app, "ada@example.com", model::Role::Admin).await;
    let acme = new_org(&app, &admin, "Acme").await;
    let globex = new_org(&app, &admin, "Globex").await;
    let (manager, m) = signed_in(&app, "m@example.com", model::Role::Manager).await;
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/users/{}", manager.id),
            Some(json!({ "all_organizations": false, "organization_ids": [acme] })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let (other, _) = signed_in(&app, "o@example.com", model::Role::ReadOnly).await;
    let other_url = format!("/api/v1/users/{}", other.id);

    // Acme, which the manager has, can be given; Globex and "all" cannot.
    let give = |body: Value| app.send(Method::PATCH, &other_url, Some(body), &m);
    assert_eq!(
        give(json!({ "all_organizations": false, "organization_ids": [acme] }))
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        give(json!({ "organization_ids": [acme, globex] }))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        give(json!({ "all_organizations": true })).await.status,
        StatusCode::FORBIDDEN
    );

    // Managers create groups (and join them), but not ones taking new organizations.
    let res = app
        .send(
            Method::POST,
            "/api/v1/groups",
            Some(json!({ "name": "Everything", "auto_add_organizations": true })),
            &m,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = app
        .send(
            Method::POST,
            "/api/v1/groups",
            Some(json!({ "name": "Mine", "organization_ids": [acme] })),
            &m,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    assert_eq!(res.json()["member_ids"], json!([manager.id]));

    // A group the manager is not in cannot be changed by them.
    let res = app
        .send(
            Method::POST,
            "/api/v1/groups",
            Some(json!({ "name": "Theirs" })),
            &admin,
        )
        .await;
    let theirs = format!("/api/v1/groups/{}", res.json()["id"].as_str().unwrap());
    assert_eq!(
        app.send(
            Method::PUT,
            &theirs,
            Some(json!({ "name": "Mine now" })),
            &m
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.send(Method::DELETE, &theirs, None, &m).await.status,
        StatusCode::FORBIDDEN
    );
    // Nor can they put people in it from the user form.
    let theirs_id = theirs.rsplit('/').next().unwrap().to_owned();
    assert_eq!(
        give(json!({ "group_ids": [theirs_id] })).await.status,
        StatusCode::FORBIDDEN
    );
}

/// Someone limited to some organizations learns nothing of the others: they
/// are 404 by id and by short id, and their ids are left out of users and
/// groups. What they may see but not change stays 403.
#[sqlx::test(migrator = "db::MIGRATOR")]
async fn other_organizations_do_not_exist_for_a_limited_user(pool: PgPool) {
    let app = TestApp::new(pool);
    let (_, admin) = signed_in(&app, "ada@example.com", model::Role::Admin).await;
    let acme = new_org(&app, &admin, "Acme").await;
    let globex = new_org(&app, &admin, "Globex").await;
    let globex_short = app
        .send(
            Method::GET,
            &format!("/api/v1/organizations/{globex}"),
            None,
            &admin,
        )
        .await
        .json()["short_id"]
        .to_string();
    let (manager, m) = signed_in(&app, "m@example.com", model::Role::Manager).await;
    let limit = json!({ "all_organizations": false, "organization_ids": [acme] });
    let res = app
        .send(
            Method::PATCH,
            &format!("/api/v1/users/{}", manager.id),
            Some(limit),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    // Someone in both, and a group with both.
    let (both, _) = signed_in(&app, "b@example.com", model::Role::ReadOnly).await;
    let both_url = format!("/api/v1/users/{}", both.id);
    let res = app
        .send(
            Method::PATCH,
            &both_url,
            Some(json!({ "all_organizations": false, "organization_ids": [acme, globex] })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    let res = app
        .send(
            Method::POST,
            "/api/v1/groups",
            Some(json!({ "name": "Both", "member_ids": [manager.id], "organization_ids": [acme, globex] })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.json());
    let group_url = format!("/api/v1/groups/{}", res.json()["id"].as_str().unwrap());
    // The group would give the manager Globex: take him out of it again, but
    // keep the group.
    let res = app
        .send(
            Method::PUT,
            &group_url,
            Some(json!({ "name": "Both", "member_ids": [], "organization_ids": [acme, globex] })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    let me = app.send(Method::GET, "/api/v1/me", None, &m).await.json();
    assert_eq!(me["all_organizations"], false);

    for (method, path) in [
        (Method::GET, format!("/api/v1/organizations/{globex}")),
        (Method::GET, format!("/api/v1/organizations/{globex_short}")),
        (Method::PATCH, format!("/api/v1/organizations/{globex}")),
        (
            Method::POST,
            format!("/api/v1/organizations/{globex}/archive"),
        ),
        (Method::GET, format!("/api/v1/organizations/{globex}/logo")),
        (
            Method::DELETE,
            format!("/api/v1/organizations/{globex}/logo"),
        ),
        (
            Method::PUT,
            format!("/api/v1/organizations/{globex}/favorite"),
        ),
        (
            Method::GET,
            format!("/api/v1/organizations/{globex}/passwords"),
        ),
        (
            Method::POST,
            format!("/api/v1/organizations/{globex}/passwords"),
        ),
        (
            Method::GET,
            format!("/api/v1/organizations/{globex_short}/passwords"),
        ),
        (
            Method::POST,
            format!("/api/v1/organizations/{globex}/password-folders"),
        ),
        (
            Method::GET,
            format!("/api/v1/organizations/{globex}/password-access"),
        ),
    ] {
        let res = app
            .send(method.clone(), &path, Some(json!({ "name": "x" })), &m)
            .await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{method} {path}");
        assert_eq!(
            res.json()["detail"],
            "No such organization.",
            "{method} {path}"
        );
    }
    // An unknown short id reads the same.
    let res = app
        .send(Method::GET, "/api/v1/organizations/123456789", None, &m)
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.json()["detail"], "No such organization.");
    // An organization one sees but may not change is still 403.
    let reader = app.login("b@example.com", PW).await;
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/organizations/{acme}/archive"),
            None,
            &reader,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    // No Globex id anywhere in what he lists.
    for path in ["/api/v1/users", "/api/v1/groups"] {
        let res = app.send(Method::GET, path, None, &m).await;
        assert_eq!(res.status, StatusCode::OK, "{path}");
        assert!(!res.body.is_empty());
        let text = String::from_utf8(res.body).unwrap();
        assert!(!text.contains(&globex), "{path}: {text}");
        assert!(text.contains(&acme), "{path}");
    }

    // What he sends back without Globex keeps Globex: he cannot take away
    // what he cannot see.
    let res = app
        .send(
            Method::PATCH,
            &both_url,
            Some(json!({ "organization_ids": [acme], "first_name": "Bea" })),
            &m,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    assert_eq!(res.json()["organization_ids"], json!([acme]));
    let after = app
        .send(Method::GET, "/api/v1/users", None, &admin)
        .await
        .json();
    let after = after
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["email"] == "b@example.com")
        .unwrap();
    let mut ids: Vec<String> = after["organization_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    ids.sort();
    let mut want = vec![acme.clone(), globex.clone()];
    want.sort();
    assert_eq!(ids, want);
}
