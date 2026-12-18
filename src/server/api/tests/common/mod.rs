// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Test harness: drives the API router in-process with `tower::ServiceExt`.

#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)]

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::PgPool;
use tower::ServiceExt;

pub struct TestApp {
    pub router: Router,
    pub pool: PgPool,
    /// What the router was built with, for tests that need its keys.
    pub state: api::AppState,
}

pub struct TestResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

impl TestResponse {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }

    pub fn content_type(&self) -> &str {
        self.headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
    }
}

impl TestApp {
    pub fn new(pool: PgPool) -> Self {
        Self::with_state(pool, |s| s)
    }

    /// An app whose state `f` adjusts first.
    pub fn with_state(pool: PgPool, f: impl FnOnce(api::AppState) -> api::AppState) -> Self {
        let key = vault::DataKey::generate().unwrap();
        let organizations_key = vault::DataKey::generate().unwrap();
        let state = f(api::AppState::new(pool.clone(), key, organizations_key));
        let router = api::app(state.clone());
        Self {
            router,
            pool,
            state,
        }
    }

    /// A login as it reaches the server over TCP from `peer`, with an
    /// `X-Forwarded-For` header if given.
    pub async fn login_from(
        &self,
        peer: &str,
        forwarded_for: Option<&str>,
        email: &str,
        password: &str,
    ) -> TestResponse {
        let peer: std::net::IpAddr = peer.parse().unwrap();
        let mut req = Request::builder()
            .method(Method::POST)
            .uri("/api/v1/auth/login")
            .header(header::CONTENT_TYPE, "application/json")
            .extension(axum::extract::ConnectInfo(std::net::SocketAddr::new(
                peer, 40000,
            )));
        if let Some(xff) = forwarded_for {
            req = req.header("x-forwarded-for", xff);
        }
        let body = serde_json::json!({ "email": email, "password": password });
        let res = self
            .router
            .clone()
            .oneshot(req.body(Body::from(body.to_string())).unwrap())
            .await
            .unwrap();
        let status = res.status();
        let headers = res.headers().clone();
        let body = res.into_body().collect().await.unwrap().to_bytes().to_vec();
        TestResponse {
            status,
            headers,
            body,
        }
    }

    pub async fn request(
        &self,
        method: Method,
        uri: &str,
        body: Option<Value>,
        headers: &[(&str, &str)],
    ) -> TestResponse {
        let mut req = Request::builder().method(method).uri(uri);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        let req = match body {
            Some(b) => req
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&b).unwrap())),
            None => req.body(Body::empty()),
        }
        .unwrap();
        let res = self.router.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let headers = res.headers().clone();
        let body = res.into_body().collect().await.unwrap().to_bytes().to_vec();
        TestResponse {
            status,
            headers,
            body,
        }
    }

    /// A request with a raw body, such as an image.
    pub async fn request_bytes(
        &self,
        method: Method,
        uri: &str,
        content_type: &str,
        body: Vec<u8>,
        headers: &[(&str, &str)],
    ) -> TestResponse {
        let mut req = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::CONTENT_TYPE, content_type);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        let res = self
            .router
            .clone()
            .oneshot(req.body(Body::from(body)).unwrap())
            .await
            .unwrap();
        let status = res.status();
        let headers = res.headers().clone();
        let body = res.into_body().collect().await.unwrap().to_bytes().to_vec();
        TestResponse {
            status,
            headers,
            body,
        }
    }

    pub async fn get(&self, uri: &str) -> (StatusCode, Value) {
        let res = self.request(Method::GET, uri, None, &[]).await;
        (res.status, res.json())
    }

    /// A GET as a signed-in client.
    pub async fn get_as(&self, uri: &str, session: &Session) -> (StatusCode, Value) {
        let res = self
            .request(Method::GET, uri, None, &[("cookie", &session.cookie)])
            .await;
        (res.status, res.json())
    }
}

/// The password [`TestApp::first_login`] chooses.
pub const OWN_PASSWORD: &str = "a password of my own choosing";

/// A signed-in client: the session cookie and its CSRF token.
#[derive(Debug, Clone)]
pub struct Session {
    pub cookie: String,
    pub csrf: String,
}

impl TestApp {
    pub async fn create_user(&self, email: &str, password: &str, role: model::Role) -> model::User {
        self.create_named_user(email, password, role, "Test", "User")
            .await
    }

    pub async fn create_named_user(
        &self,
        email: &str,
        password: &str,
        role: model::Role,
        first_name: &str,
        last_name: &str,
    ) -> model::User {
        let new = model::NewUser::new(email, first_name, last_name, role).unwrap();
        let hash = authn::hash_password(password).unwrap();
        db::users::create(&mut self.pool.acquire().await.unwrap(), &new, &hash)
            .await
            .unwrap()
    }

    pub async fn try_login(&self, email: &str, password: &str) -> TestResponse {
        self.request(
            Method::POST,
            "/api/v1/auth/login",
            Some(serde_json::json!({ "email": email, "password": password })),
            &[],
        )
        .await
    }

    pub async fn login(&self, email: &str, password: &str) -> Session {
        let res = self.try_login(email, password).await;
        assert_eq!(res.status, StatusCode::OK, "login failed: {}", res.json());
        let set_cookie = res
            .headers
            .get(header::SET_COOKIE)
            .and_then(|v| v.to_str().ok())
            .unwrap()
            .to_owned();
        let cookie = set_cookie.split(';').next().unwrap().to_owned();
        let csrf = res.json()["csrf_token"].as_str().unwrap().to_owned();
        Session { cookie, csrf }
    }

    /// The first sign-in of a user someone else created: with the temporary
    /// password, then choosing [`OWN_PASSWORD`], as the web app makes them.
    /// The session it returns stays signed in.
    pub async fn first_login(&self, email: &str, temporary: &str) -> Session {
        let res = self.try_login(email, temporary).await;
        assert_eq!(res.status, StatusCode::OK, "login failed: {}", res.json());
        assert_eq!(res.json()["password_change_required"], true);
        let session = self.login(email, temporary).await;
        let res = self
            .send(
                Method::POST,
                "/api/v1/me/password",
                Some(serde_json::json!({
                    "current_password": temporary,
                    "new_password": OWN_PASSWORD,
                })),
                &session,
            )
            .await;
        assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.json());
        session
    }

    /// A request as a signed-in client, with cookie and CSRF header.
    pub async fn send(
        &self,
        method: Method,
        uri: &str,
        body: Option<Value>,
        session: &Session,
    ) -> TestResponse {
        self.request(
            method,
            uri,
            body,
            &[("cookie", &session.cookie), ("x-csrf-token", &session.csrf)],
        )
        .await
    }
}
