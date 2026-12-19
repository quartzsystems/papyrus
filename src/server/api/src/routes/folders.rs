// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! What folders of passwords and of documents share: their request bodies
//! and how their errors read.

use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{error::ApiError, routes::passwords::present};

/// A new folder.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewFolder {
    pub name: String,
    /// The folder to put it in; absent or `null` for the top level.
    #[serde(default)]
    pub parent_id: Option<Uuid>,
}

/// Changes to a folder. Absent fields stay as they are.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateFolder {
    pub name: Option<String>,
    /// Another folder to put it in; `null` moves it to the top level. Not
    /// itself, nor a folder inside it.
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<Uuid>)]
    pub parent_id: Option<Option<Uuid>>,
}

/// A folder change the database refused.
pub fn problem(e: db::Error) -> ApiError {
    match e {
        db::Error::Conflict("folder_name_taken") => ApiError::conflict(
            "folder_name_taken",
            "There is already a folder with this name there.",
        ),
        db::Error::Invalid(what) => ApiError::validation(format!("folder: {what}.")),
        other => other.into(),
    }
}

/// Deleting a folder whose subfolder would clash with one a level up.
pub fn delete_problem(e: db::Error) -> ApiError {
    match e {
        db::Error::Conflict("folder_name_taken") => ApiError::conflict(
            "folder_name_taken",
            "A folder inside it has the same name as one it would move next to; rename one first.",
        ),
        other => other.into(),
    }
}
