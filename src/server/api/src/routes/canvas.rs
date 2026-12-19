// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! What a canvas holds: cards, pictures and groups. Edits save as they are
//! made; there is no draft.

use std::collections::HashSet;

use axum::extract::State;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use authz::{Action, Resource};
use model::CanvasContent;

use crate::{
    AppState,
    error::{ApiError, ApiResult, Problem},
    extract::{Json, Path},
    routes::{
        document_content::editable,
        documents::{readable, resolve, writable},
        passwords::audit,
    },
    session::{ClientIp, CurrentSession},
};

/// The longest a canvas is stored, in characters.
const MAX_STORED_CHARS: usize = 1_000_000;

/// What a node is.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CanvasNodeKind {
    /// Text, in Markdown, in a shape.
    Card,
    /// A picture attached to the canvas.
    Media,
    /// A titled frame; moving it moves what is inside.
    Group,
}

/// The outline of a card: the common shapes of diagrams.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CanvasShape {
    Rectangle,
    Rounded,
    Diamond,
    Parallelogram,
    Ellipse,
    /// A predefined process: a rectangle with bars at its sides.
    Process,
    /// A page with a wavy foot.
    Document,
    /// A database.
    Cylinder,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CanvasAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CanvasOutline {
    Solid,
    Dashed,
    Dotted,
    /// No outline.
    None,
}

/// One thing on a canvas. Places and sizes are in canvas units: screen
/// pixels at 100%.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CanvasNode {
    /// Made by the editor; unique on the canvas, 1 to 64 characters.
    pub id: String,
    pub kind: CanvasNodeKind,
    pub x: f64,
    pub y: f64,
    /// From 10 to 100,000.
    pub width: f64,
    /// From 10 to 100,000.
    pub height: f64,
    /// A card's Markdown, or a group's title.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// `red`, `orange`, `yellow`, `green`, `cyan`, `purple` or `#rrggbb`;
    /// absent for the default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<CanvasShape>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<CanvasAlign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outline: Option<CanvasOutline>,
    /// The attachment of this canvas a media node shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachment: Option<Uuid>,
    /// A group folded down to its title, hiding what it holds.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub collapsed: bool,
}

/// What a canvas holds, drawn in order: later nodes are on top.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CanvasNodes {
    pub nodes: Vec<CanvasNode>,
}

/// A canvas, and whether the reader may change it.
#[derive(Debug, Serialize, ToSchema)]
pub struct CanvasView {
    pub nodes: Vec<CanvasNode>,
    pub editable: bool,
}

/// The views here and the model have the same JSON; one becomes the other
/// through it.
fn convert<A: Serialize, B: serde::de::DeserializeOwned>(a: &A) -> ApiResult<B> {
    serde_json::to_value(a)
        .and_then(serde_json::from_value)
        .map_err(ApiError::internal)
}

fn canvas_only(document: &db::documents::Document) -> ApiResult<()> {
    if document.kind != "canvas" {
        return Err(ApiError::conflict(
            "not_canvas",
            "Only canvases hold nodes.",
        ));
    }
    Ok(())
}

/// What a canvas holds.
#[utoipa::path(
    get,
    path = "/documents/{id}/canvas",
    tag = "documents",
    operation_id = "getCanvas",
    params(("id" = String, Path, description = "Document id or short id")),
    security(("session" = [])),
    responses(
        (status = OK, description = "The canvas", body = CanvasView),
        (status = NOT_FOUND, description = "No such document",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Not a canvas",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn canvas(
    State(state): State<AppState>,
    current: CurrentSession,
    Path(id): Path<String>,
) -> ApiResult<axum::Json<CanvasView>> {
    let mut conn = state.pool.acquire().await.map_err(ApiError::internal)?;
    let id = resolve(&mut conn, &id).await?;
    let org = readable(&mut conn, &current, id).await?;
    let document = db::documents::get(&mut *conn, id).await?;
    canvas_only(&document)?;
    let content = CanvasContent::parse(&db::documents::canvas(&mut *conn, id).await?)
        .map_err(|e| ApiError::internal(format!("stored canvas {id}: {e}")))?;
    let editable = current
        .authorize(Action::DocumentUpdate, Resource::Organization(org))
        .is_ok()
        && !document.is_archived()
        && writable(&mut conn, org).await.is_ok();
    let nodes: CanvasNodes = convert(&content)?;
    Ok(axum::Json(CanvasView {
        nodes: nodes.nodes,
        editable,
    }))
}

/// Save what a canvas holds, all of it.
#[utoipa::path(
    put,
    path = "/documents/{id}/canvas",
    tag = "documents",
    operation_id = "saveCanvas",
    params(("id" = Uuid, Path, description = "Document id")),
    request_body = CanvasNodes,
    security(("session" = [], "csrf" = [])),
    responses(
        (status = OK, description = "Saved", body = CanvasView),
        (status = NOT_FOUND, description = "No such document",
            body = Problem, content_type = "application/problem+json"),
        (status = FORBIDDEN, description = "Not allowed",
            body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Archived, or not a canvas",
            body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid input",
            body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn save_canvas(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    current: CurrentSession,
    Path(id): Path<Uuid>,
    Json(body): Json<CanvasNodes>,
) -> ApiResult<axum::Json<CanvasView>> {
    let content: CanvasContent = convert(&body)?;
    content.validate()?;
    let stored = content.to_stored();
    if stored.chars().count() > MAX_STORED_CHARS {
        return Err(ApiError::validation(
            "content: the canvas is too large to save.",
        ));
    }
    let mut tx = state.pool.begin().await.map_err(ApiError::internal)?;
    let (org, document) = editable(&mut tx, &current, id).await?;
    canvas_only(&document)?;
    // Pictures are of this canvas's own attachments.
    let own: HashSet<Uuid> =
        db::attachments::of(&mut *tx, db::related_items::ItemRef::document(id))
            .await?
            .into_iter()
            .map(|a| a.id)
            .collect();
    if content.attachments().any(|a| !own.contains(&a)) {
        return Err(ApiError::validation(
            "content: a picture is not attached to this canvas.",
        ));
    }
    if db::documents::canvas(&mut *tx, id).await? != stored {
        db::documents::save_canvas(&mut *tx, id, &stored, current.user().id).await?;
        db::audit::record(
            &mut *tx,
            &audit(
                &current,
                ip,
                "document.canvas_save",
                org,
                "document",
                id,
                serde_json::json!({ "name": document.name, "nodes": content.nodes.len() }),
            ),
        )
        .await?;
    }
    tx.commit().await.map_err(ApiError::internal)?;
    let nodes: CanvasNodes = convert(&content)?;
    Ok(axum::Json(CanvasView {
        nodes: nodes.nodes,
        editable: true,
    }))
}
