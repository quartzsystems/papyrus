// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! HTTP API: routes, handlers, middleware and the OpenAPI document.
//!
//! Every route is registered through `utoipa-axum`, so a route cannot exist
//! without appearing in the OpenAPI document.

pub mod error;
mod routes;

use axum::{Json, Router, routing::get};
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;

pub use error::{ApiError, Problem};

/// Shared state for every handler.
#[derive(Clone)]
pub struct AppState {
    pub pool: db::PgPool,
}

impl AppState {
    pub fn new(pool: db::PgPool) -> Self {
        Self { pool }
    }
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Papyrus API",
        description = "Self-hosted IT documentation platform.",
        license(name = "MIT", identifier = "MIT")
    ),
    tags((name = "system", description = "Liveness, readiness and version"))
)]
struct ApiDoc;

/// All `/api/v1` routes with their OpenAPI fragments.
fn v1() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(utoipa_axum::routes!(routes::health::health))
        .routes(utoipa_axum::routes!(routes::ready::ready))
}

fn build() -> (Router<AppState>, utoipa::openapi::OpenApi) {
    let (router, mut doc) = OpenApiRouter::with_openapi(ApiDoc::openapi())
        .nest("/api/v1", v1())
        .split_for_parts();
    doc.info.version = release::VERSION.to_owned();
    (router, doc)
}

/// The OpenAPI document, as printed by `papyrus openapi`.
pub fn openapi() -> utoipa::openapi::OpenApi {
    build().1
}

/// The API application: `/api/v1/*`, `/api/openapi.json`, and problem+json 404s
/// for any other `/api/...` path.
pub fn app(state: AppState) -> Router {
    let (router, doc) = build();
    router
        .route("/api/openapi.json", get(move || async move { Json(doc) }))
        .route("/api", axum::routing::any(error::api_not_found))
        .route("/api/{*rest}", axum::routing::any(error::api_not_found))
        .with_state(state)
}
