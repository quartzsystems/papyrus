// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! HTTP API: routes, handlers, middleware and the OpenAPI document.
//!
//! Every route is registered through `utoipa-axum`, so a route cannot exist
//! without appearing in the OpenAPI document. Routes are either public
//! (health, readiness, login and its second step) or protected; every protected route sits behind
//! [`session::require_session`].

pub mod attachment_store;
pub mod client_ip;
pub mod error;
mod extract;
mod hashing;
mod mailer;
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
    /// Password reset e-mails asked for, per address and client.
    pub reset_limiter: Arc<rate_limit::LoginLimiter>,
    /// Password reveals and one-time codes per user.
    pub reveal_limiter: Arc<rate_limit::RevealLimiter>,
    /// Slots for argon2id runs; see [`hashing`].
    pub hashing: Arc<tokio::sync::Semaphore>,
    /// Whose `X-Forwarded-For` is believed; see [`client_ip`].
    pub trusted_proxies: Arc<client_ip::TrustedProxies>,
    /// The `auth` instance key: seals users' TOTP secrets.
    pub auth_key: Arc<vault::DataKey>,
    /// The `organizations` instance key: wraps each organization's data key,
    /// which seals its stored passwords.
    pub organizations_key: Arc<vault::DataKey>,
    /// Where attachments' contents are kept.
    pub attachments: Arc<attachment_store::AttachmentStore>,
}

impl AppState {
    pub fn new(
        pool: db::PgPool,
        auth_key: vault::DataKey,
        organizations_key: vault::DataKey,
    ) -> Self {
        Self {
            pool,
            login_limiter: Arc::new(rate_limit::LoginLimiter::new(rate_limit::Limits::default())),
            reset_limiter: Arc::new(rate_limit::LoginLimiter::new(rate_limit::Limits::RESETS)),
            reveal_limiter: Arc::new(rate_limit::RevealLimiter::default()),
            hashing: hashing::semaphore(),
            trusted_proxies: Arc::new(client_ip::TrustedProxies::default()),
            auth_key: Arc::new(auth_key),
            organizations_key: Arc::new(organizations_key),
            // A directory of its own until `with_attachments_dir` names one,
            // so tests never share files.
            attachments: Arc::new(attachment_store::AttachmentStore::new(
                std::env::temp_dir().join(format!("papyrus-attachments-{}", uuid::Uuid::now_v7())),
            )),
        }
    }

    /// Keeps attachments' contents in `dir`.
    #[must_use]
    pub fn with_attachments_dir(mut self, dir: impl Into<std::path::PathBuf>) -> Self {
        self.attachments = Arc::new(attachment_store::AttachmentStore::new(dir));
        self
    }

    /// Believes `X-Forwarded-For` from these proxies (the default: loopback).
    #[must_use]
    pub fn with_trusted_proxies(mut self, proxies: client_ip::TrustedProxies) -> Self {
        self.trusted_proxies = Arc::new(proxies);
        self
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
        (name = "mfa", description = "Your second sign-in factor"),
        (name = "settings", description = "Instance settings"),
        (name = "users", description = "User accounts and profile pictures"),
        (name = "roles", description = "Built-in and custom roles"),
        (name = "groups", description = "Groups of users and their organizations"),
        (name = "organizations", description = "Client organizations"),
        (name = "passwords", description = "Passwords stored for organizations"),
        (name = "documents", description = "Documents of organizations and their folders"),
        (name = "items", description = "Attachments and related items of documented items"),
        (name = "admin", description = "Instance administration"),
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
        .routes(routes!(routes::mfa::verify))
        .routes(routes!(routes::branding::branding))
        .routes(routes!(routes::password_reset::request))
        .routes(routes!(routes::password_reset::check))
        .routes(routes!(routes::password_reset::complete))
        .routes(routes!(routes::branding::logo))
}

/// Routes that require a session (and CSRF on mutating methods).
fn protected() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(routes::auth::logout))
        .routes(routes!(routes::auth::me))
        .routes(routes!(routes::sessions::list_mine))
        .routes(routes!(routes::sessions::revoke_mine))
        .routes(routes!(routes::mfa::status))
        .routes(routes!(routes::mfa::enroll))
        .routes(routes!(routes::mfa::confirm))
        .routes(routes!(routes::mfa::disable))
        .routes(routes!(routes::mfa::regenerate_recovery_codes))
        .routes(routes!(routes::mfa::reset))
        .routes(routes!(
            routes::settings::security,
            routes::settings::update_security
        ))
        .routes(routes!(routes::settings::password_policy))
        .routes(routes!(
            routes::branding::settings,
            routes::branding::update_settings
        ))
        .routes(routes!(
            routes::branding::set_logo,
            routes::branding::remove_logo
        ))
        .routes(routes!(
            routes::email::settings,
            routes::email::update_settings
        ))
        .routes(routes!(routes::email::send_test))
        .routes(routes!(routes::password_reset::send))
        .routes(routes!(
            routes::sidebar::default_layout,
            routes::sidebar::update_default_layout
        ))
        .routes(routes!(
            routes::sidebar::organization_layout,
            routes::sidebar::update_organization_layout,
            routes::sidebar::reset_organization_layout
        ))
        .routes(routes!(routes::admin::ping))
        .routes(routes!(routes::users::list, routes::users::create))
        .routes(routes!(routes::users::update, routes::users::delete))
        .routes(routes!(routes::users::avatar))
        .routes(routes!(routes::users::change_my_password))
        .routes(routes!(routes::users::reset_password))
        .routes(routes!(routes::roles::list, routes::roles::create))
        .routes(routes!(routes::roles::update, routes::roles::delete))
        .routes(routes!(routes::groups::list, routes::groups::create))
        .routes(routes!(routes::groups::update, routes::groups::delete))
        .routes(routes!(
            routes::users::set_my_avatar,
            routes::users::remove_my_avatar
        ))
        .routes(routes!(
            routes::organizations::list,
            routes::organizations::create
        ))
        .routes(routes!(
            routes::organizations::get,
            routes::organizations::update
        ))
        .routes(routes!(routes::organizations::archive))
        .routes(routes!(routes::home::get))
        .routes(routes!(routes::activity_log::list))
        .routes(routes!(routes::activity_log::categories))
        .routes(routes!(routes::home::set_quick_notes))
        .routes(routes!(routes::home::activity))
        .routes(routes!(routes::organizations::shortcuts))
        .routes(routes!(
            routes::organizations::logo,
            routes::organizations::set_logo,
            routes::organizations::remove_logo
        ))
        .routes(routes!(
            routes::organizations::favorite,
            routes::organizations::unfavorite
        ))
        .routes(routes!(
            routes::organizations::list_types,
            routes::organizations::create_type
        ))
        .routes(routes!(routes::organizations::rename_type))
        .routes(routes!(routes::organizations::archive_type))
        .routes(routes!(
            routes::organizations::list_statuses,
            routes::organizations::create_status
        ))
        .routes(routes!(routes::organizations::rename_status))
        .routes(routes!(routes::organizations::archive_status))
        .routes(routes!(routes::passwords::list, routes::passwords::create))
        .routes(routes!(routes::passwords::get, routes::passwords::update))
        .routes(routes!(routes::passwords::archive))
        .routes(routes!(routes::passwords::restore))
        .routes(routes!(routes::passwords::reveal))
        .routes(routes!(routes::passwords::one_time_code))
        .routes(routes!(routes::passwords::create_folder))
        .routes(routes!(
            routes::passwords::update_folder,
            routes::passwords::delete_folder
        ))
        .routes(routes!(routes::passwords::access_options))
        .routes(routes!(
            routes::document_statuses::list,
            routes::document_statuses::create
        ))
        .routes(routes!(routes::document_statuses::update))
        .routes(routes!(routes::document_statuses::archive))
        .routes(routes!(routes::documents::list, routes::documents::create))
        .routes(routes!(routes::documents::get, routes::documents::update))
        .routes(routes!(routes::documents::upload))
        .routes(routes!(routes::documents::file))
        .routes(routes!(routes::documents::archive))
        .routes(routes!(routes::documents::restore))
        .routes(routes!(routes::document_content::get))
        .routes(routes!(
            routes::document_content::save_draft,
            routes::document_content::discard_draft
        ))
        .routes(routes!(routes::document_content::publish))
        .routes(routes!(routes::document_content::revisions))
        .routes(routes!(routes::document_content::revision))
        .routes(routes!(routes::document_content::restore_revision))
        .routes(routes!(routes::document_content::access))
        .routes(routes!(routes::document_content::passwords))
        .routes(routes!(routes::canvas::canvas, routes::canvas::save_canvas))
        .routes(routes!(routes::documents::create_folder))
        .routes(routes!(
            routes::documents::update_folder,
            routes::documents::delete_folder
        ))
        .routes(routes!(routes::password_revisions::list))
        .routes(routes!(routes::password_revisions::get))
        .routes(routes!(routes::password_revisions::restore))
        .routes(routes!(
            routes::items::list_password_attachments,
            routes::items::attach_to_password
        ))
        .routes(routes!(
            routes::items::list_document_attachments,
            routes::items::attach_to_document
        ))
        .routes(routes!(
            routes::items::list_document_related,
            routes::items::add_document_related
        ))
        .routes(routes!(routes::items::download))
        .routes(routes!(routes::items::delete_attachment))
        .routes(routes!(
            routes::items::list_password_related,
            routes::items::add_password_related
        ))
        .routes(routes!(routes::items::remove_related))
        .routes(routes!(routes::items::list_organization_items))
        .routes(routes!(
            routes::password_categories::list,
            routes::password_categories::create
        ))
        .routes(routes!(routes::password_categories::rename))
        .routes(routes!(routes::password_categories::archive))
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

/// Swagger UI, in debug builds only. Loads its assets from a CDN so release
/// builds carry nothing for it; that needs a policy of its own, which the
/// instance-wide one (`papyrus serve`) then leaves alone.
#[cfg(debug_assertions)]
async fn swagger_ui() -> impl axum::response::IntoResponse {
    const POLICY: &str = "default-src 'none'; script-src https://unpkg.com 'unsafe-inline'; \
        style-src https://unpkg.com; img-src 'self' data: https://unpkg.com; connect-src 'self'; \
        frame-ancestors 'none'; base-uri 'none'; form-action 'none'";
    (
        [(axum::http::header::CONTENT_SECURITY_POLICY, POLICY)],
        axum::response::Html(
            r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Papyrus API</title>
<link rel="stylesheet" href="https://unpkg.com/swagger-ui-dist@5/swagger-ui.css">
</head>
<body>
<div id="swagger-ui"></div>
<script src="https://unpkg.com/swagger-ui-dist@5/swagger-ui-bundle.js" crossorigin></script>
<script>
window.ui = SwaggerUIBundle({ url: "/api/openapi.json", dom_id: "#swagger-ui", withCredentials: true });
</script>
</body>
</html>"##,
        ),
    )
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
    let router = public
        .merge(protected)
        .route("/api/openapi.json", get(move || async move { Json(doc) }));
    #[cfg(debug_assertions)]
    let router = router.route("/api/docs", get(swagger_ui));
    router
        .route("/api", axum::routing::any(error::api_not_found))
        .route("/api/{*rest}", axum::routing::any(error::api_not_found))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            client_ip::resolve,
        ))
        .with_state(state)
}
