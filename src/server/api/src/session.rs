// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Session cookie, session middleware and CSRF enforcement.

use std::{net::IpAddr, sync::Arc};

use axum::{
    extract::{FromRequestParts, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header, request::Parts},
    middleware::Next,
    response::Response,
};
use time::Duration;

use crate::{AppState, error::ApiError};

/// Name of the session cookie. `__Host-`: the browser keeps it only if it is
/// `Secure`, has `Path=/` and no `Domain`, so no subdomain can set or shadow it.
pub const SESSION_COOKIE: &str = "__Host-papyrus_session";
/// Header carrying the CSRF token on mutating requests.
pub const CSRF_HEADER: &str = "x-csrf-token";
/// Absolute session lifetime.
pub const SESSION_TTL: Duration = Duration::hours(12);
/// Name of the cookie that carries a sign-in waiting for its second factor.
/// Its narrow `Path` rules out `__Host-`; `__Secure-` still requires `Secure`.
pub const MFA_COOKIE: &str = "__Secure-papyrus_mfa";
/// The only path the MFA cookie is sent to.
pub const MFA_COOKIE_PATH: &str = "/api/v1/auth/mfa";
/// How long the second factor may take after the password.
pub const MFA_CHALLENGE_TTL: Duration = Duration::minutes(5);

/// What a session may still reach while the instance requires MFA and its user
/// has not set it up: their own session, the enrollment steps and signing out.
pub const MFA_ENROLLMENT_ROUTES: &[(&str, &str)] = &[
    ("GET", "/api/v1/me"),
    ("GET", "/api/v1/me/mfa"),
    ("POST", "/api/v1/me/mfa/totp/enroll"),
    ("POST", "/api/v1/me/mfa/totp/confirm"),
    ("POST", "/api/v1/auth/logout"),
];

fn allowed_before_enrollment(method: &Method, path: &str) -> bool {
    MFA_ENROLLMENT_ROUTES
        .iter()
        .any(|(m, p)| method.as_str() == *m && path == *p)
}

/// What a session may still reach while its user's password is temporary:
/// their own session, the password change (with the policy it must meet) and
/// signing out.
pub const PASSWORD_CHANGE_ROUTES: &[(&str, &str)] = &[
    ("GET", "/api/v1/me"),
    ("POST", "/api/v1/me/password"),
    ("GET", "/api/v1/password-policy"),
    ("POST", "/api/v1/auth/logout"),
];

fn allowed_before_password_change(method: &Method, path: &str) -> bool {
    PASSWORD_CHANGE_ROUTES
        .iter()
        .any(|(m, p)| method.as_str() == *m && path == *p)
}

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

/// Client address of the request, as [`crate::client_ip::resolve`] worked it
/// out: the TCP peer, or behind a trusted proxy the address it forwarded.
#[derive(Debug, Clone, Copy)]
pub struct ClientIp(pub Option<IpAddr>);

impl<S: Send + Sync> FromRequestParts<S> for ClientIp {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        Ok(Self(
            parts
                .extensions
                .get::<crate::client_ip::ClientAddr>()
                .and_then(|c| c.0),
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
    HeaderValue::from_static(
        "__Host-papyrus_session=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Lax",
    )
}

/// `Set-Cookie` value that removes the session cookie's old name,
/// `papyrus_session`, left from before the `__Host-` prefix: it is never
/// read, only cleared at sign-out so browsers stop sending it.
pub fn clear_legacy_session_cookie() -> HeaderValue {
    HeaderValue::from_static("papyrus_session=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Lax")
}

/// `Set-Cookie` value that stores a sign-in challenge token.
pub fn mfa_cookie(secret: &str) -> Result<HeaderValue, ApiError> {
    HeaderValue::from_str(&format!(
        "{MFA_COOKIE}={secret}; Path={MFA_COOKIE_PATH}; Max-Age={}; HttpOnly; Secure; SameSite=Strict",
        MFA_CHALLENGE_TTL.whole_seconds()
    ))
    .map_err(ApiError::internal)
}

/// `Set-Cookie` value that removes the challenge cookie.
pub fn clear_mfa_cookie() -> HeaderValue {
    HeaderValue::from_static(
        "__Secure-papyrus_mfa=; Path=/api/v1/auth/mfa; Max-Age=0; HttpOnly; Secure; SameSite=Strict",
    )
}

/// Middleware for every protected route: requires a valid session, and for
/// mutating methods a CSRF header matching the session's token. While the
/// instance requires MFA of a user who has none, only
/// [`MFA_ENROLLMENT_ROUTES`] are let through.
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
    // Keeps it from ending for being idle.
    db::sessions::touch(&state.pool, &session).await?;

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

    // First a password of their own, then (if required) a second factor: the
    // enrollment gate applies only once the password is theirs, so the
    // password change and its policy are not refused for lack of MFA.
    if session.password_change_required {
        if !allowed_before_password_change(req.method(), req.uri().path()) {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "password_change_required",
                "Choose a new password to continue.",
            ));
        }
    } else if session.mfa_enrollment_required()
        && !allowed_before_enrollment(req.method(), req.uri().path())
    {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "mfa_enrollment_required",
            "Set up two-factor authentication to continue.",
        ));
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
            HeaderValue::from_static("a=1; __Host-papyrus_session=tok; b=2"),
        );
        assert_eq!(cookie(&h, SESSION_COOKIE), Some("tok"));
        assert_eq!(cookie(&h, "missing"), None);
        let mut empty = HeaderMap::new();
        empty.append(
            header::COOKIE,
            HeaderValue::from_static("__Host-papyrus_session="),
        );
        assert_eq!(cookie(&empty, SESSION_COOKIE), None);
        // The old name is not the session cookie.
        let mut old = HeaderMap::new();
        old.append(
            header::COOKIE,
            HeaderValue::from_static("papyrus_session=tok"),
        );
        assert_eq!(cookie(&old, SESSION_COOKIE), None);
    }

    #[test]
    fn session_cookie_is_locked_down() {
        let v = session_cookie("abc").unwrap();
        let s = v.to_str().unwrap();
        assert!(s.starts_with("__Host-papyrus_session=abc;"), "{s}");
        for attr in ["HttpOnly", "Secure", "SameSite=Lax", "Path=/;"] {
            assert!(s.contains(attr), "{s} lacks {attr}");
        }
        // `__Host-` cookies must not name a domain.
        assert!(!s.contains("Domain"), "{s}");
        for clear in [clear_session_cookie(), clear_legacy_session_cookie()] {
            let c = clear.to_str().unwrap();
            assert!(c.contains("Max-Age=0") && c.contains("Path=/;"), "{c}");
        }
        assert!(
            clear_session_cookie()
                .to_str()
                .unwrap()
                .starts_with("__Host-papyrus_session=;")
        );
        assert!(
            clear_legacy_session_cookie()
                .to_str()
                .unwrap()
                .starts_with("papyrus_session=;")
        );
    }

    #[test]
    fn mfa_cookie_is_scoped_to_verification() {
        let v = mfa_cookie("abc").unwrap();
        let s = v.to_str().unwrap();
        for attr in [
            "__Secure-papyrus_mfa=abc",
            "HttpOnly",
            "Secure",
            "SameSite=Strict",
            "Path=/api/v1/auth/mfa;",
            "Max-Age=300",
        ] {
            assert!(s.contains(attr), "{s} lacks {attr}");
        }
        assert!(clear_mfa_cookie().to_str().unwrap().contains("Max-Age=0"));
    }

    #[test]
    fn only_enrollment_routes_before_enrollment() {
        assert!(allowed_before_enrollment(&Method::GET, "/api/v1/me"));
        assert!(allowed_before_enrollment(
            &Method::POST,
            "/api/v1/me/mfa/totp/enroll"
        ));
        assert!(!allowed_before_enrollment(&Method::POST, "/api/v1/me"));
        assert!(!allowed_before_enrollment(
            &Method::GET,
            "/api/v1/organizations"
        ));
        assert!(!allowed_before_enrollment(
            &Method::POST,
            "/api/v1/me/mfa/totp/disable"
        ));
    }

    #[test]
    fn only_the_password_change_before_a_new_password() {
        assert!(allowed_before_password_change(&Method::GET, "/api/v1/me"));
        assert!(allowed_before_password_change(
            &Method::POST,
            "/api/v1/me/password"
        ));
        assert!(allowed_before_password_change(
            &Method::POST,
            "/api/v1/auth/logout"
        ));
        assert!(!allowed_before_password_change(
            &Method::POST,
            "/api/v1/me/mfa/totp/enroll"
        ));
        assert!(!allowed_before_password_change(
            &Method::GET,
            "/api/v1/organizations"
        ));
    }

    #[test]
    fn mutating_methods() {
        assert!(!is_mutating(&Method::GET));
        assert!(is_mutating(&Method::POST));
        assert!(is_mutating(&Method::PATCH));
        assert!(is_mutating(&Method::DELETE));
    }
}
