// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Reads the root `VERSION` file and the git build identifier and hands both to
//! the crate as compile-time environment variables.

use std::{
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn main() -> Result<(), Box<dyn Error>> {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let root = manifest_dir.join("../../..");
    let version_file = root.join("VERSION");

    println!("cargo:rerun-if-changed={}", version_file.display());
    println!("cargo:rerun-if-env-changed=PAPYRUS_BUILD_ID");
    println!("cargo:rerun-if-env-changed=PAPYRUS_VERSION_OVERRIDE");

    // PAPYRUS_VERSION_OVERRIDE exists only for the install/update test, which
    // needs a second, higher-versioned build of the same commit.
    let version = match env::var("PAPYRUS_VERSION_OVERRIDE") {
        Ok(v) if !v.trim().is_empty() => v.trim().to_owned(),
        _ => fs::read_to_string(&version_file)
            .map_err(|e| format!("cannot read {}: {e}", version_file.display()))?
            .trim()
            .to_owned(),
    };
    if !is_version(&version) {
        return Err(format!("VERSION must be MAJOR.MINOR.PATCH, found {version:?}").into());
    }

    let build_id = match env::var("PAPYRUS_BUILD_ID") {
        Ok(v) if !v.trim().is_empty() => v.trim().to_owned(),
        _ => git(&root, &["describe", "--always", "--dirty"]).unwrap_or_else(|| "unknown".into()),
    };

    if let Some(git_dir) = git(&root, &["rev-parse", "--absolute-git-dir"]) {
        for name in ["HEAD", "index"] {
            let path = Path::new(&git_dir).join(name);
            if path.exists() {
                println!("cargo:rerun-if-changed={}", path.display());
            }
        }
    }

    println!("cargo:rustc-env=PAPYRUS_RELEASE_VERSION={version}");
    println!("cargo:rustc-env=PAPYRUS_RELEASE_BUILD_ID={build_id}");
    Ok(())
}

fn is_version(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.bytes().all(|b| b.is_ascii_digit())
                && (p.len() == 1 || !p.starts_with('0'))
        })
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8(out.stdout).ok()?.trim().to_owned();
    (!s.is_empty()).then_some(s)
}
