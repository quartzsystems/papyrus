// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! HTTP API: routes, handlers, middleware and the OpenAPI document.
//!
//! Every route is registered through `utoipa-axum`, so a route cannot exist
//! without appearing in the OpenAPI document.

mod routes;

use axum::{Json, Router, routing::get};
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;

pub use routes::health::Health;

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
fn v1() -> OpenApiRouter {
    OpenApiRouter::new().routes(utoipa_axum::routes!(routes::health::health))
}

fn build() -> (Router, utoipa::openapi::OpenApi) {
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

/// The API application: `/api/v1/*` and `/api/openapi.json`.
pub fn app() -> Router {
    let (router, doc) = build();
    router.route("/api/openapi.json", get(move || async move { Json(doc) }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::Request};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    #[tokio::test]
    async fn health_reports_version() {
        let res = app()
            .oneshot(Request::get("/api/v1/health").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), 200);
        let body = res.into_body().collect().await.unwrap().to_bytes();
        let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(v["status"], "ok");
        assert_eq!(v["version"], release::VERSION);
    }

    #[test]
    fn openapi_version_comes_from_release() {
        let doc = openapi();
        assert_eq!(doc.info.version, release::VERSION);
        assert!(doc.paths.paths.contains_key("/api/v1/health"));
    }
}
