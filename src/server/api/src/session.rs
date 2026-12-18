// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Session cookie, session middleware and CSRF enforcement.

use std::{net::IpAddr, net::SocketAddr, sync::Arc};

use axum::{
    extract::{ConnectInfo, FromRequestParts, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header, request::Parts},
    middleware::Next,
    response::Response,
};
use time::Duration;

use crate::{AppState, error::ApiError};

/// Name of the session cookie.
pub const SESSION_COOKIE: &str = "papyrus_session";
/// Header carrying the CSRF token on mutating requests.
pub const CSRF_HEADER: &str = "x-csrf-token";
/// Absolute session lifetime.
pub const SESSION_TTL: Duration = Duration::hours(12);

/// The authenticated session of the current request, put in place by
/// [`require_session`].
#[derive(Debug, Clone)]
pub struct CurrentSession(pub Arc<db::sessions::ActiveSession>);

impl CurrentSession {
    pub fn user(&self) -> &model::User {
        &self.0.user
    }

    /// What the user may do.
    pub fn access(&self) -> &model::Access {
        &self.0.access
    }

    /// The actor for authorization decisions.
    pub fn actor(&self) -> authz::Actor<'_> {
        authz::Actor {
            user_id: self.0.user.id,
            role: self.0.user.role,
            access: &self.0.access,
        }
    }

    /// Checks `action` on `resource` for this session's user.
    pub fn authorize(
        &self,
        action: authz::Action,
        resource: authz::Resource,
    ) -> Result<(), ApiError> {
        Ok(authz::authorize(&self.actor(), action, resource)?)
    }
}

impl<S: Send + Sync> FromRequestParts<S> for CurrentSession {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<CurrentSession>()
            .cloned()
            .ok_or_else(|| ApiError::unauthorized("Sign in required."))
    }
}

/// Client address of the request, from the TCP connection.
#[derive(Debug, Clone, Copy)]
pub struct ClientIp(pub Option<IpAddr>);

impl<S: Send + Sync> FromRequestParts<S> for ClientIp {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        Ok(Self(
            parts
                .extensions
                .get::<ConnectInfo<SocketAddr>>()
                .map(|c| c.0.ip()),
        ))
    }
}

fn is_mutating(method: &Method) -> bool {
    !matches!(
        *method,
        Method::GET | Method::HEAD | Method::OPTIONS | Method::TRACE
    )
}

/// Reads one cookie from the `Cookie` headers.
pub fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v)
        .filter(|v| !v.is_empty())
}

/// `Set-Cookie` value that stores a session token.
pub fn session_cookie(secret: &str) -> Result<HeaderValue, ApiError> {
    HeaderValue::from_str(&format!(
        "{SESSION_COOKIE}={secret}; Path=/; Max-Age={}; HttpOnly; Secure; SameSite=Lax",
        SESSION_TTL.whole_seconds()
    ))
    .map_err(ApiError::internal)
}

/// `Set-Cookie` value that removes the session cookie.
pub fn clear_session_cookie() -> HeaderValue {
    HeaderValue::from_static("papyrus_session=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Lax")
}

/// Middleware for every protected route: requires a valid session, and for
/// mutating methods a CSRF header matching the session's token.
pub async fn require_session(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let token = cookie(req.headers(), SESSION_COOKIE)
        .ok_or_else(|| ApiError::unauthorized("Sign in required."))?;
    let session = db::sessions::find_active(&state.pool, &authn::hash_session_token(token))
        .await?
        .ok_or_else(|| ApiError::unauthorized("The session has expired or is invalid."))?;

    if is_mutating(req.method()) {
        let presented = req
            .headers()
            .get(CSRF_HEADER)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if !authn::csrf_matches(presented, &session.csrf_token) {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "csrf_failed",
                "Missing or invalid X-CSRF-Token header.",
            ));
        }
    }

    req.extensions_mut()
        .insert(CurrentSession(Arc::new(session)));
    Ok(next.run(req).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_cookie_among_others() {
        let mut h = HeaderMap::new();
        h.append(
            header::COOKIE,
            HeaderValue::from_static("a=1; papyrus_session=tok; b=2"),
        );
        assert_eq!(cookie(&h, SESSION_COOKIE), Some("tok"));
        assert_eq!(cookie(&h, "missing"), None);
        let mut empty = HeaderMap::new();
        empty.append(header::COOKIE, HeaderValue::from_static("papyrus_session="));
        assert_eq!(cookie(&empty, SESSION_COOKIE), None);
    }

    #[test]
    fn session_cookie_is_locked_down() {
        let v = session_cookie("abc").unwrap();
        let s = v.to_str().unwrap();
        for attr in ["HttpOnly", "Secure", "SameSite=Lax", "Path=/"] {
            assert!(s.contains(attr), "{s} lacks {attr}");
        }
    }

    #[test]
    fn mutating_methods() {
        assert!(!is_mutating(&Method::GET));
        assert!(is_mutating(&Method::POST));
        assert!(is_mutating(&Method::PATCH));
        assert!(is_mutating(&Method::DELETE));
    }
}
