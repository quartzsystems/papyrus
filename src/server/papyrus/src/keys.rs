// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Loads and validates the master key file at startup.

use std::path::Path;

use anyhow::{Context, Result};
use zeroize::Zeroizing;

/// Reads `master_key_file`. Refuses a key file that other users can read, and
/// anything that is not base64 of 32 bytes.
pub fn load_master_key(path: &Path) -> Result<vault::MasterKey> {
    let text = Zeroizing::new(std::fs::read_to_string(path).with_context(|| {
        format!(
            "reading the master key {} (the package creates it on install)",
            path.display()
        )
    })?);
    check_permissions(path)?;
    vault::MasterKey::from_base64(&text)
        .with_context(|| format!("invalid master key in {}", path.display()))
}

#[cfg(unix)]
fn check_permissions(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(path)?.permissions().mode();
    if mode & 0o077 != 0 {
        anyhow::bail!(
            "{} is readable by other users (mode {:o}); run: chmod 600 {}",
            path.display(),
            mode & 0o777,
            path.display()
        );
    }
    Ok(())
}

#[cfg(not(unix))]
fn check_permissions(_path: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, name: &str, contents: &str) -> std::path::PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, contents).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        p
    }

    fn tempdir() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("papyrus-keys-{}", uuid_like()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn uuid_like() -> String {
        format!(
            "{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        )
    }

    #[test]
    fn loads_valid_key_and_rejects_bad_ones() {
        let d = tempdir();
        let (_, encoded) = vault::MasterKey::generate().unwrap();
        assert!(load_master_key(&write(&d, "good", &format!("{}\n", encoded.as_str()))).is_ok());
        assert!(load_master_key(&write(&d, "bad", "nope")).is_err());
        assert!(load_master_key(&d.join("missing")).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn rejects_world_readable_key() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempdir();
        let (_, encoded) = vault::MasterKey::generate().unwrap();
        let p = write(&d, "open", encoded.as_str());
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(load_master_key(&p).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
