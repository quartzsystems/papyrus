// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Product version and build identifier, fixed at build time.
//!
//! The version comes from the root `VERSION` file and nowhere else. The build
//! identifier is `git describe --always --dirty`, `unknown` without git, or the
//! value of `PAPYRUS_BUILD_ID` when it is set at build time.

/// Product version, `MAJOR.MINOR.PATCH`.
pub const VERSION: &str = env!("PAPYRUS_RELEASE_VERSION");

/// Build identifier, for example `76d8546` or `76d8546-dirty`.
pub const BUILD_ID: &str = env!("PAPYRUS_RELEASE_BUILD_ID");

/// `VERSION (BUILD_ID)`, as printed by `papyrus --version`.
pub const LONG_VERSION: &str = concat!(
    env!("PAPYRUS_RELEASE_VERSION"),
    " (",
    env!("PAPYRUS_RELEASE_BUILD_ID"),
    ")"
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_three_numbers() {
        let parts: Vec<&str> = VERSION.split('.').collect();
        assert_eq!(parts.len(), 3);
        assert!(parts.iter().all(|p| p.parse::<u64>().is_ok()));
    }

    #[test]
    fn build_id_is_not_empty() {
        assert!(!BUILD_ID.is_empty());
        assert!(LONG_VERSION.starts_with(VERSION));
    }
}
