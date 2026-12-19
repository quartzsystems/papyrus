// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The sidebar inside an organization: headers, and the pages listed under
//! each. One layout is the instance's default; an organization may have its
//! own instead.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::ValidationError;

/// The most headers a layout has.
pub const MAX_SIDEBAR_GROUPS: usize = 20;
/// The longest header, in characters.
pub const MAX_SIDEBAR_TITLE_CHARS: usize = 60;

/// A page of an organization the sidebar can list. Home is always first and
/// is not one of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SidebarItem {
    Contacts,
    Locations,
    Passwords,
    Documents,
    Vendors,
    Configurations,
}

impl SidebarItem {
    /// Every page, in the default order.
    pub const ALL: [Self; 6] = [
        Self::Contacts,
        Self::Locations,
        Self::Passwords,
        Self::Documents,
        Self::Vendors,
        Self::Configurations,
    ];
}

/// A header and the pages under it, in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SidebarGroup {
    pub title: String,
    pub items: Vec<SidebarItem>,
}

/// The headers, in order. A page under no header is not listed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SidebarLayout {
    pub groups: Vec<SidebarGroup>,
}

impl Default for SidebarLayout {
    /// One header, Primary, with every page.
    fn default() -> Self {
        Self {
            groups: vec![SidebarGroup {
                title: "Primary".to_owned(),
                items: SidebarItem::ALL.to_vec(),
            }],
        }
    }
}

impl SidebarLayout {
    /// The layout with its headers trimmed, if it keeps the rules: at most
    /// [`MAX_SIDEBAR_GROUPS`] headers, each named, and each page under one
    /// header at most.
    pub fn new(groups: Vec<SidebarGroup>) -> Result<Self, ValidationError> {
        if groups.len() > MAX_SIDEBAR_GROUPS {
            return Err(ValidationError::new(
                "groups",
                format!("at most {MAX_SIDEBAR_GROUPS} headers"),
            ));
        }
        let mut seen = HashSet::new();
        let mut titles = HashSet::new();
        let mut out = Vec::with_capacity(groups.len());
        for g in groups {
            let title = g.title.trim().to_owned();
            if title.is_empty() {
                return Err(ValidationError::new("groups", "every header needs a name"));
            }
            if title.chars().count() > MAX_SIDEBAR_TITLE_CHARS {
                return Err(ValidationError::new(
                    "groups",
                    format!("headers are at most {MAX_SIDEBAR_TITLE_CHARS} characters"),
                ));
            }
            if !titles.insert(title.to_lowercase()) {
                return Err(ValidationError::new(
                    "groups",
                    format!("there are two headers named {title}"),
                ));
            }
            for item in &g.items {
                if !seen.insert(*item) {
                    return Err(ValidationError::new(
                        "groups",
                        "a page can be under one header only",
                    ));
                }
            }
            out.push(SidebarGroup {
                title,
                items: g.items,
            });
        }
        Ok(Self { groups: out })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(title: &str, items: &[SidebarItem]) -> SidebarGroup {
        SidebarGroup {
            title: title.to_owned(),
            items: items.to_vec(),
        }
    }

    #[test]
    fn the_default_lists_every_page_under_primary() {
        let d = SidebarLayout::default();
        assert_eq!(d.groups.len(), 1);
        assert_eq!(d.groups[0].title, "Primary");
        assert_eq!(d.groups[0].items, SidebarItem::ALL);
    }

    #[test]
    fn headers_are_trimmed_named_and_distinct() {
        let l = SidebarLayout::new(vec![group("  Core ", &[SidebarItem::Passwords])]).unwrap();
        assert_eq!(l.groups[0].title, "Core");
        assert!(SidebarLayout::new(vec![group(" ", &[])]).is_err());
        assert!(SidebarLayout::new(vec![group(&"x".repeat(61), &[])]).is_err());
        assert!(SidebarLayout::new(vec![group("Core", &[]), group("core", &[])]).is_err());
        assert!(SidebarLayout::new(vec![group("x", &[]); 21]).is_err());
    }

    #[test]
    fn a_page_is_under_one_header_at_most() {
        assert!(
            SidebarLayout::new(vec![
                group("A", &[SidebarItem::Documents]),
                group("B", &[SidebarItem::Documents]),
            ])
            .is_err()
        );
        // Pages under no header are hidden; that is allowed.
        let l = SidebarLayout::new(vec![group("A", &[SidebarItem::Documents])]).unwrap();
        assert_eq!(l.groups[0].items, [SidebarItem::Documents]);
    }

    #[test]
    fn reads_what_it_writes() {
        let json = serde_json::to_value(SidebarLayout::default()).unwrap();
        assert_eq!(json["groups"][0]["items"][4], "vendors");
        let back: SidebarLayout = serde_json::from_value(json).unwrap();
        assert_eq!(back, SidebarLayout::default());
    }
}
