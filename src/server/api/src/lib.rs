// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! HTTP API: routes, handlers, middleware and the OpenAPI document.
//!
//! Every route is registered through `utoipa-axum`, so a route cannot exist
//! without appearing in the OpenAPI document. Routes are either public
//! (health, readiness, login) or protected; every protected route sits behind
//! [`session::require_session`].

pub mod error;
mod extract;
pub mod rate_limit;
mod routes;
pub mod session;
mod views;

use std::sync::Arc;

use axum::{Json, Router, middleware, routing::get};
use utoipa::{
    Modify, OpenApi,
    openapi::security::{ApiKey, ApiKeyValue, SecurityScheme},
};
use utoipa_axum::{router::OpenApiRouter, routes};

pub use error::{ApiError, Problem};

/// Shared state for every handler.
#[derive(Clone)]
pub struct AppState {
    pub pool: db::PgPool,
    pub login_limiter: Arc<rate_limit::LoginLimiter>,
}

impl AppState {
    pub fn new(pool: db::PgPool) -> Self {
        Self {
            pool,
            login_limiter: Arc::new(rate_limit::LoginLimiter::new(rate_limit::Limits::default())),
        }
    }
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Papyrus API",
        description = "Self-hosted IT documentation platform.",
        license(name = "MIT", identifier = "MIT")
    ),
    modifiers(&SecuritySchemes),
    tags(
        (name = "system", description = "Liveness, readiness and version"),
        (name = "auth", description = "Sessions"),
        (name = "organizations", description = "Client organizations"),
    )
)]
struct ApiDoc;

struct SecuritySchemes;

impl Modify for SecuritySchemes {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "session",
            SecurityScheme::ApiKey(ApiKey::Cookie(ApiKeyValue::with_description(
                session::SESSION_COOKIE,
                "Session cookie set by POST /api/v1/auth/login.",
            ))),
        );
        components.add_security_scheme(
            "csrf",
            SecurityScheme::ApiKey(ApiKey::Header(ApiKeyValue::with_description(
                "X-CSRF-Token",
                "The session's csrf_token; required on every mutating request.",
            ))),
        );
    }
}

/// Routes that need no session.
fn public() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(routes::health::health))
        .routes(routes!(routes::ready::ready))
        .routes(routes!(routes::auth::login))
}

/// Routes that require a session (and CSRF on mutating methods).
fn protected() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(routes::auth::logout))
        .routes(routes!(routes::auth::me))
        .routes(routes!(
            routes::organizations::list,
            routes::organizations::create
        ))
        .routes(routes!(
            routes::organizations::get,
            routes::organizations::update
        ))
        .routes(routes!(routes::organizations::archive))
}

struct Parts {
    public: Router<AppState>,
    protected: Router<AppState>,
    doc: utoipa::openapi::OpenApi,
}

fn parts() -> Parts {
    let (public, mut doc) = OpenApiRouter::with_openapi(ApiDoc::openapi())
        .nest("/api/v1", public())
        .split_for_parts();
    let (protected, protected_doc) = OpenApiRouter::new()
        .nest("/api/v1", protected())
        .split_for_parts();
    doc.merge(protected_doc);
    doc.info.version = release::VERSION.to_owned();
    Parts {
        public,
        protected,
        doc,
    }
}

/// The OpenAPI document, as printed by `papyrus openapi`.
pub fn openapi() -> utoipa::openapi::OpenApi {
    parts().doc
}

/// The API application: `/api/v1/*`, `/api/openapi.json`, and problem+json 404s
/// for any other `/api/...` path.
pub fn app(state: AppState) -> Router {
    let Parts {
        public,
        protected,
        doc,
    } = parts();
    let protected = protected.route_layer(middleware::from_fn_with_state(
        state.clone(),
        session::require_session,
    ));
    public
        .merge(protected)
        .route("/api/openapi.json", get(move || async move { Json(doc) }))
        .route("/api", axum::routing::any(error::api_not_found))
        .route("/api/{*rest}", axum::routing::any(error::api_not_found))
        .with_state(state)
}
