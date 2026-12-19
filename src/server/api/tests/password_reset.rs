// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Resetting a forgotten password by e-mail, through a small SMTP server of
//! the test's own that keeps what it is sent.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::Duration;

use axum::http::{Method, StatusCode};
use common::{Session, TestApp};
use serde_json::json;
use sqlx::PgPool;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
    sync::mpsc,
};

const PW: &str = "correct horse battery staple";
const NEW_PW: &str = "a brand new passphrase";
const SITE: &str = "https://papyrus.example.com";

/// Listens for SMTP on a free port and hands over each message's data.
async fn mail_server() -> (u16, mpsc::UnboundedReceiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        loop {
            let Ok((socket, _)) = listener.accept().await else {
                return;
            };
            let tx = tx.clone();
            tokio::spawn(async move {
                let (read, mut write) = socket.into_split();
                let mut lines = BufReader::new(read).lines();
                write.write_all(b"220 test ESMTP\r\n").await.unwrap();
                let mut data: Option<String> = None;
                while let Ok(Some(line)) = lines.next_line().await {
                    if let Some(d) = data.as_mut() {
                        if line == "." {
                            tx.send(data.take().unwrap()).unwrap();
                            write.write_all(b"250 queued\r\n").await.unwrap();
                        } else {
                            d.push_str(&line);
                            d.push('\n');
                        }
                        continue;
                    }
                    let verb = line.get(..4).unwrap_or("").to_ascii_uppercase();
                    let reply: &[u8] = match verb.as_str() {
                        "EHLO" => b"250-test\r\n250 8BITMIME\r\n",
                        "DATA" => {
                            data = Some(String::new());
                            b"354 go ahead\r\n"
                        }
                        "QUIT" => {
                            write.write_all(b"221 bye\r\n").await.unwrap();
                            return;
                        }
                        _ => b"250 ok\r\n",
                    };
                    write.write_all(reply).await.unwrap();
                }
            });
        }
    });
    (port, rx)
}

/// The next message, with quoted-printable line breaks joined.
async fn next_mail(rx: &mut mpsc::UnboundedReceiver<String>) -> String {
    let raw = tokio::time::timeout(Duration::from_secs(10), rx.recv())
        .await
        .expect("no e-mail came")
        .unwrap();
    raw.replace("=\n", "").replace("=3D", "=")
}

/// The token of the reset link in a message.
fn token_in(mail: &str) -> String {
    let start = mail.find("/reset-password#").expect("no link") + "/reset-password#".len();
    mail[start..]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect()
}

async fn set_up(app: &TestApp, admin: &Session, port: u16) {
    let res = app
        .send(
            Method::PUT,
            "/api/v1/settings/branding",
            Some(json!({ "radius": "xs", "site_url": SITE })),
            admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let res = app
        .send(
            Method::PUT,
            "/api/v1/settings/email",
            Some(json!({
                "enabled": true,
                "host": "127.0.0.1",
                "port": port,
                "security": "none",
                "auth": "none",
                "from_address": "papyrus@example.com",
                "from_name": "Papyrus",
            })),
            admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
}

async fn post(app: &TestApp, uri: &str, body: serde_json::Value) -> common::TestResponse {
    app.request(Method::POST, uri, Some(body), &[]).await
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn a_forgotten_password_is_reset_from_an_emailed_link(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    app.create_named_user("ann@example.com", PW, model::Role::Admin, "Ann", "Admin")
        .await;
    app.create_named_user("ed@example.com", PW, model::Role::Editor, "Ed", "Editor")
        .await;
    let ann = app.login("ann@example.com", PW).await;
    let ed_elsewhere = app.login("ed@example.com", PW).await;

    // Until e-mail and the site URL are set, the sign-in page does not offer it.
    let (_, look) = app.get("/api/v1/branding").await;
    assert_eq!(look["password_reset"], false);
    let res = post(
        &app,
        "/api/v1/auth/password-reset",
        json!({ "email": "ed@example.com" }),
    )
    .await;
    assert_eq!(res.status, StatusCode::CONFLICT);

    let (port, mut mail) = mail_server().await;
    set_up(&app, &ann, port).await;
    let (_, look) = app.get("/api/v1/branding").await;
    assert_eq!(look["password_reset"], true);

    // An unknown address gets the same answer, and no mail.
    let res = post(
        &app,
        "/api/v1/auth/password-reset",
        json!({ "email": "nobody@example.com" }),
    )
    .await;
    assert_eq!(res.status, StatusCode::ACCEPTED);
    let res = post(
        &app,
        "/api/v1/auth/password-reset",
        json!({ "email": "ED@example.com " }),
    )
    .await;
    assert_eq!(res.status, StatusCode::ACCEPTED);
    let message = next_mail(&mut mail).await;
    assert!(
        message.contains("Subject: Reset your Papyrus password"),
        "{message}"
    );
    assert!(message.contains("To: ed@example.com"), "{message}");
    assert!(message.contains("Hello Ed,"));
    assert!(message.contains("within 60 minutes"));
    assert!(message.contains(&format!("{SITE}/reset-password#")));
    let token = token_in(&message);
    assert_eq!(token.len(), 43);
    assert!(mail.try_recv().is_err(), "the unknown address got mail");

    // Only the token's hash is stored.
    let stored: Vec<Vec<u8>> = sqlx::query_scalar("select token_hash from password_resets")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(stored.len(), 1);
    assert_ne!(stored[0], token.as_bytes());

    let res = post(
        &app,
        "/api/v1/auth/password-reset/check",
        json!({ "token": token }),
    )
    .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let res = post(
        &app,
        "/api/v1/auth/password-reset/check",
        json!({ "token": "nope" }),
    )
    .await;
    assert_eq!(res.status, StatusCode::GONE);

    // The policy still applies.
    let res = post(
        &app,
        "/api/v1/auth/password-reset/complete",
        json!({ "token": token, "password": "short" }),
    )
    .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let res = post(
        &app,
        "/api/v1/auth/password-reset/complete",
        json!({ "token": token, "password": NEW_PW }),
    )
    .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.json());

    // The new password works, the old one does not, and Ed is signed out elsewhere.
    assert_eq!(
        app.try_login("ed@example.com", PW).await.status,
        StatusCode::UNAUTHORIZED
    );
    app.login("ed@example.com", NEW_PW).await;
    let (status, _) = app.get_as("/api/v1/me", &ed_elsewhere).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // The link works once.
    let res = post(
        &app,
        "/api/v1/auth/password-reset/complete",
        json!({ "token": token, "password": "yet another passphrase" }),
    )
    .await;
    assert_eq!(res.status, StatusCode::GONE);

    let actions: Vec<String> = sqlx::query_scalar(
        "select action from audit_log where action like 'user.password_reset%' order by id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        actions,
        [
            "user.password_reset_requested",
            "user.password_reset_completed"
        ]
    );
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn only_the_newest_link_works_and_requests_are_limited(pool: PgPool) {
    let app = TestApp::new(pool);
    app.create_named_user("ann@example.com", PW, model::Role::Admin, "Ann", "Admin")
        .await;
    let ed = app
        .create_named_user("ed@example.com", PW, model::Role::Editor, "Ed", "Editor")
        .await;
    let ann = app.login("ann@example.com", PW).await;
    let (port, mut mail) = mail_server().await;
    set_up(&app, &ann, port).await;

    let ask = || {
        post(
            &app,
            "/api/v1/auth/password-reset",
            json!({ "email": "ed@example.com" }),
        )
    };
    assert_eq!(ask().await.status, StatusCode::ACCEPTED);
    let first = token_in(&next_mail(&mut mail).await);
    assert_eq!(ask().await.status, StatusCode::ACCEPTED);
    let second = token_in(&next_mail(&mut mail).await);
    let check = |t: &str| {
        post(
            &app,
            "/api/v1/auth/password-reset/check",
            json!({ "token": t }),
        )
    };
    assert_eq!(check(&first).await.status, StatusCode::GONE);
    assert_eq!(check(&second).await.status, StatusCode::NO_CONTENT);

    // A third from here is the last this hour.
    assert_eq!(ask().await.status, StatusCode::ACCEPTED);
    let third = token_in(&next_mail(&mut mail).await);
    assert_eq!(ask().await.status, StatusCode::TOO_MANY_REQUESTS);

    // Changing the password another way ends the link.
    let res = app
        .send(
            Method::POST,
            &format!("/api/v1/users/{}/password", ed.id),
            Some(json!({ "password": "a temporary passphrase" })),
            &ann,
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.json());
    assert_eq!(check(&third).await.status, StatusCode::GONE);
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn an_administrator_emails_a_link_that_lasts_a_day(pool: PgPool) {
    let app = TestApp::new(pool);
    let ann = app
        .create_named_user("ann@example.com", PW, model::Role::Admin, "Ann", "Admin")
        .await;
    let ed = app
        .create_named_user("ed@example.com", PW, model::Role::Editor, "Ed", "Editor")
        .await;
    let ann_s = app.login("ann@example.com", PW).await;
    let ed_s = app.login("ed@example.com", PW).await;
    let (port, mut mail) = mail_server().await;
    set_up(&app, &ann_s, port).await;

    let send = |who: &model::User, by: &Session| {
        let uri = format!("/api/v1/users/{}/password-reset-email", who.id);
        let by = by.clone();
        let app = &app;
        async move { app.send(Method::POST, &uri, None, &by).await }
    };
    assert_eq!(send(&ann, &ed_s).await.status, StatusCode::FORBIDDEN);
    assert_eq!(send(&ann, &ann_s).await.status, StatusCode::CONFLICT);
    let res = send(&ed, &ann_s).await;
    assert_eq!(res.status, StatusCode::ACCEPTED, "{}", res.json());
    let message = next_mail(&mut mail).await;
    assert!(message.contains("Ann Admin sent you a link"), "{message}");
    assert!(message.contains("within 24 hours"));
    // Ed's password still works until the link is used.
    app.login("ed@example.com", PW).await;
}
