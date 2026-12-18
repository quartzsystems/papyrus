// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The web UI. Release builds embed `src/web/app/dist` and serve it with an SPA
//! fallback; debug builds proxy to the Vite dev server instead.

use axum::{Router, routing::get};

// Each build profile uses only one of these crates; name the other one so the
// unused-dependency lint stays meaningful.
#[cfg(not(debug_assertions))]
use hyper_util as _;
#[cfg(debug_assertions)]
use rust_embed as _;

/// Adds the UI as the fallback for every path the API does not handle.
pub fn attach(router: Router) -> Router {
    router.fallback(get(handler))
}

/// Cache policy: Vite puts content-hashed files under `assets/`, so they never
/// change; everything else (`index.html`, favicons) must be revalidated.
#[cfg(any(not(debug_assertions), test))]
fn cache_control(path: &str) -> &'static str {
    if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    }
}

/// Whether a missing path should fall back to `index.html` (client-side
/// routes) rather than 404 (missing static files).
#[cfg(any(not(debug_assertions), test))]
fn is_spa_route(path: &str) -> bool {
    !path.starts_with("assets/")
        && !path
            .rsplit('/')
            .next()
            .is_some_and(|last| last.contains('.'))
}

#[cfg(not(debug_assertions))]
mod embedded {
    use axum::{
        body::Body,
        http::{HeaderMap, HeaderValue, StatusCode, Uri, header},
        response::{IntoResponse, Response},
    };
    use rust_embed::RustEmbed;

    #[derive(RustEmbed)]
    #[folder = "../../web/app/dist"]
    struct Assets;

    fn etag(hash: [u8; 32]) -> String {
        let hex: String = hash[..16].iter().map(|b| format!("{b:02x}")).collect();
        format!("\"{hex}\"")
    }

    fn serve(path: &str, headers: &HeaderMap) -> Option<Response> {
        let file = Assets::get(path)?;
        let tag = etag(file.metadata.sha256_hash());
        let cache = super::cache_control(path);
        let not_modified = headers
            .get(header::IF_NONE_MATCH)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.split(',').any(|t| t.trim() == tag));

        let mut res = if not_modified {
            StatusCode::NOT_MODIFIED.into_response()
        } else {
            let mut res = Response::new(Body::from(file.data.into_owned()));
            if let Ok(ct) = HeaderValue::from_str(file.metadata.mimetype()) {
                res.headers_mut().insert(header::CONTENT_TYPE, ct);
            }
            res
        };
        let h = res.headers_mut();
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
        if let Ok(tag) = HeaderValue::from_str(&tag) {
            h.insert(header::ETAG, tag);
        }
        h.insert(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        );
        Some(res)
    }

    pub async fn handler(uri: Uri, headers: HeaderMap) -> Response {
        let path = uri.path().trim_start_matches('/');
        if !path.is_empty() {
            if let Some(res) = serve(path, &headers) {
                return res;
            }
            if !super::is_spa_route(path) {
                return StatusCode::NOT_FOUND.into_response();
            }
        }
        serve("index.html", &headers).unwrap_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                "This build does not include the web UI.",
            )
                .into_response()
        })
    }
}

#[cfg(not(debug_assertions))]
use embedded::handler;

#[cfg(debug_assertions)]
mod dev_proxy {
    use std::sync::OnceLock;

    use axum::{
        body::Body,
        extract::Request,
        http::{HeaderValue, StatusCode, Uri, header},
        response::{IntoResponse, Response},
    };
    use hyper_util::{
        client::legacy::{Client, connect::HttpConnector},
        rt::TokioExecutor,
    };

    /// The Vite dev server started by `just dev`.
    const VITE: &str = "127.0.0.1:5173";

    fn client() -> &'static Client<HttpConnector, Body> {
        static CLIENT: OnceLock<Client<HttpConnector, Body>> = OnceLock::new();
        CLIENT.get_or_init(|| Client::builder(TokioExecutor::new()).build_http())
    }

    pub async fn handler(mut req: Request) -> Response {
        let path = req
            .uri()
            .path_and_query()
            .map_or("/", |p| p.as_str())
            .to_owned();
        let Ok(uri) = format!("http://{VITE}{path}").parse::<Uri>() else {
            return StatusCode::BAD_REQUEST.into_response();
        };
        *req.uri_mut() = uri;
        req.headers_mut()
            .insert(header::HOST, HeaderValue::from_static("localhost:5173"));
        match client().request(req).await {
            Ok(res) => res.map(Body::new),
            Err(e) => (
                StatusCode::BAD_GATEWAY,
                format!(
                    "Debug build: the UI is served by Vite on {VITE}, which is not reachable ({e}). \
                     Run `just dev` and open http://localhost:5173."
                ),
            )
                .into_response(),
        }
    }
}

#[cfg(debug_assertions)]
use dev_proxy::handler;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashed_assets_are_immutable_and_html_is_revalidated() {
        assert!(cache_control("assets/index-Csi93p1u.js").contains("immutable"));
        assert_eq!(cache_control("index.html"), "no-cache");
        assert_eq!(cache_control("favicon.ico"), "no-cache");
    }

    #[test]
    fn client_routes_fall_back_but_missing_files_do_not() {
        assert!(is_spa_route("organizations/123"));
        assert!(is_spa_route("login"));
        assert!(!is_spa_route("assets/missing.js"));
        assert!(!is_spa_route("missing.png"));
        assert!(!is_spa_route("assets/anything"));
    }
}
