// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! What a canvas holds: cards, pictures and groups, placed on an endless
//! plane. It is kept as JSON, checked here before it is saved.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::ValidationError;

/// The most nodes a canvas holds.
pub const MAX_CANVAS_NODES: usize = 2000;
/// The longest text of one node, in characters.
pub const MAX_CANVAS_TEXT_CHARS: usize = 10_000;
/// How far from the middle of the plane a node may be, either way.
const MAX_COORDINATE: f64 = 1_000_000.0;
/// The largest side of a node.
const MAX_SIDE: f64 = 100_000.0;
/// The smallest side of a node.
const MIN_SIDE: f64 = 10.0;

/// What a node is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    /// Text in a shape.
    Card,
    /// A picture attached to the canvas.
    Media,
    /// A titled frame; moving it moves what is inside.
    Group,
}

/// The outline of a card: the common shapes of diagrams.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeShape {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutlineStyle {
    Solid,
    Dashed,
    Dotted,
    /// No outline.
    None,
}

/// One thing on a canvas. Positions and sizes are in canvas units, which are
/// screen pixels at 100%.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanvasNode {
    /// Made by the editor; unique on the canvas.
    pub id: String,
    pub kind: NodeKind,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// A card's text, or a group's title.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// A named colour (`red`, `orange`, `yellow`, `green`, `cyan`, `purple`)
    /// or `#rrggbb`; absent for the default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<NodeShape>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<TextAlign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outline: Option<OutlineStyle>,
    /// The attachment a media node shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachment: Option<Uuid>,
    /// A group folded down to its title, hiding what it holds.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub collapsed: bool,
}

/// Everything on a canvas, drawn in order: later nodes are on top.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanvasContent {
    #[serde(default)]
    pub nodes: Vec<CanvasNode>,
}

const NAMED_COLORS: [&str; 6] = ["red", "orange", "yellow", "green", "cyan", "purple"];

fn color_ok(c: &str) -> bool {
    NAMED_COLORS.contains(&c)
        || (c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|ch| ch.is_ascii_hexdigit()))
}

impl CanvasContent {
    /// The canvas a document's stored text holds: empty for no text.
    pub fn parse(stored: &str) -> Result<Self, ValidationError> {
        if stored.trim().is_empty() {
            return Ok(Self::default());
        }
        let content: Self = serde_json::from_str(stored)
            .map_err(|e| ValidationError::new("content", format!("not a canvas: {e}")))?;
        content.validate()?;
        Ok(content)
    }

    /// Checks the rules: how many nodes, unique ids, sizes and places within
    /// bounds, colours, text length, and a picture for each media node.
    pub fn validate(&self) -> Result<(), ValidationError> {
        let bad = |m: String| Err(ValidationError::new("content", m));
        if self.nodes.len() > MAX_CANVAS_NODES {
            return bad(format!("at most {MAX_CANVAS_NODES} nodes"));
        }
        let mut ids = HashSet::new();
        for n in &self.nodes {
            if n.id.is_empty() || n.id.len() > 64 {
                return bad("node ids are 1 to 64 characters".into());
            }
            if !ids.insert(n.id.as_str()) {
                return bad(format!("two nodes have id {}", n.id));
            }
            let place = [n.x, n.y];
            if place
                .iter()
                .any(|v| !v.is_finite() || v.abs() > MAX_COORDINATE)
            {
                return bad(format!("node {} is out of bounds", n.id));
            }
            let size = [n.width, n.height];
            if size
                .iter()
                .any(|v| !v.is_finite() || !(MIN_SIDE..=MAX_SIDE).contains(v))
            {
                return bad(format!("node {} has a bad size", n.id));
            }
            if n.text.chars().count() > MAX_CANVAS_TEXT_CHARS {
                return bad(format!(
                    "a node's text is at most {MAX_CANVAS_TEXT_CHARS} characters"
                ));
            }
            if let Some(c) = &n.color
                && !color_ok(c)
            {
                return bad(format!("node {} has an unknown colour", n.id));
            }
            if n.collapsed && n.kind != NodeKind::Group {
                return bad(format!("node {}: only a group folds", n.id));
            }
            if (n.kind == NodeKind::Media) != n.attachment.is_some() {
                return bad(format!(
                    "node {}: media, and only media, shows an attachment",
                    n.id
                ));
            }
        }
        Ok(())
    }

    /// The attachments the canvas shows.
    pub fn attachments(&self) -> impl Iterator<Item = Uuid> + '_ {
        self.nodes.iter().filter_map(|n| n.attachment)
    }

    /// The canvas as stored.
    pub fn to_stored(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(id: &str) -> CanvasNode {
        CanvasNode {
            id: id.into(),
            kind: NodeKind::Card,
            x: 0.0,
            y: 0.0,
            width: 240.0,
            height: 60.0,
            text: String::new(),
            color: None,
            shape: None,
            align: None,
            outline: None,
            attachment: None,
            collapsed: false,
        }
    }

    #[test]
    fn empty_text_is_an_empty_canvas() {
        assert_eq!(CanvasContent::parse("").unwrap(), CanvasContent::default());
    }

    #[test]
    fn reads_what_it_writes() {
        let mut c = card("a");
        c.text = "Firewall".into();
        c.color = Some("#a1b2c3".into());
        c.shape = Some(NodeShape::Diamond);
        c.outline = Some(OutlineStyle::Dashed);
        let content = CanvasContent { nodes: vec![c] };
        let stored = content.to_stored();
        assert!(stored.contains(r#""shape":"diamond""#));
        assert!(!stored.contains("attachment"));
        assert_eq!(CanvasContent::parse(&stored).unwrap(), content);
    }

    #[test]
    fn refuses_what_breaks_the_rules() {
        let check = |nodes: Vec<CanvasNode>| CanvasContent { nodes }.validate();
        assert!(check(vec![card("a"), card("a")]).is_err());
        let mut c = card("a");
        c.color = Some("magenta".into());
        assert!(check(vec![c]).is_err());
        let mut c = card("a");
        c.width = 0.0;
        assert!(check(vec![c]).is_err());
        let mut c = card("a");
        c.x = f64::NAN;
        assert!(check(vec![c]).is_err());
        let mut c = card("a");
        c.kind = NodeKind::Media;
        assert!(check(vec![c]).is_err());
        assert!(CanvasContent::parse(r#"{"nodes":[],"extra":1}"#).is_err());
        assert!(CanvasContent::parse("not json").is_err());
    }
}
