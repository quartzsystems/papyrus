// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Configuration: `/etc/papyrus/config.toml`, every key overridable by a
//! `PAPYRUS_*` environment variable.
//!
//! | key               | environment variable       | default                    |
//! |-------------------|----------------------------|----------------------------|
//! | `listen`          | `PAPYRUS_LISTEN`           | `127.0.0.1:8080`           |
//! | `database_url`    | `PAPYRUS_DATABASE_URL`     | none (required)            |
//! | `public_url`      | `PAPYRUS_PUBLIC_URL`       | `http://localhost:8080`    |
//! | `master_key_file` | `PAPYRUS_MASTER_KEY_FILE`  | `/etc/papyrus/master.key`  |
//! | `log.format`      | `PAPYRUS_LOG_FORMAT`       | `text` (`text` or `json`)  |

use std::{
    fmt,
    net::SocketAddr,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, anyhow, bail};
use serde::Deserialize;

pub const DEFAULT_CONFIG_FILE: &str = "/etc/papyrus/config.toml";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogFormat {
    Text,
    Json,
}

#[derive(Clone)]
pub struct Config {
    pub listen: SocketAddr,
    database_url: Option<String>,
    pub public_url: String,
    pub master_key_file: PathBuf,
    pub log_format: LogFormat,
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("listen", &self.listen)
            .field(
                "database_url",
                &self.database_url.as_ref().map(|_| "<redacted>"),
            )
            .field("public_url", &self.public_url)
            .field("master_key_file", &self.master_key_file)
            .field("log_format", &self.log_format)
            .finish()
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    listen: Option<String>,
    database_url: Option<String>,
    public_url: Option<String>,
    master_key_file: Option<PathBuf>,
    #[serde(default)]
    log: RawLog,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLog {
    format: Option<String>,
}

impl Config {
    /// Loads the configuration file and applies environment overrides.
    ///
    /// `explicit` is the `--config` flag or `PAPYRUS_CONFIG`; an explicitly named
    /// file must exist. The default file is optional, so development works without
    /// one.
    pub fn load(explicit: Option<&Path>) -> Result<Self> {
        let (path, required) = match explicit {
            Some(p) => (p.to_path_buf(), true),
            None => (PathBuf::from(DEFAULT_CONFIG_FILE), false),
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && !required => String::new(),
            Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
        };
        Self::from_parts(&text, |k| std::env::var(k).ok())
            .with_context(|| format!("invalid configuration ({})", path.display()))
    }

    fn from_parts(toml_text: &str, env: impl Fn(&str) -> Option<String>) -> Result<Self> {
        let mut raw: RawConfig = toml::from_str(toml_text)?;

        let env = |key: &str| env(key).filter(|v| !v.is_empty());
        if let Some(v) = env("PAPYRUS_LISTEN") {
            raw.listen = Some(v);
        }
        if let Some(v) = env("PAPYRUS_DATABASE_URL") {
            raw.database_url = Some(v);
        }
        if let Some(v) = env("PAPYRUS_PUBLIC_URL") {
            raw.public_url = Some(v);
        }
        if let Some(v) = env("PAPYRUS_MASTER_KEY_FILE") {
            raw.master_key_file = Some(PathBuf::from(v));
        }
        if let Some(v) = env("PAPYRUS_LOG_FORMAT") {
            raw.log.format = Some(v);
        }

        let listen = raw.listen.as_deref().unwrap_or("127.0.0.1:8080");
        let listen = listen
            .parse()
            .map_err(|_| anyhow!("listen: '{listen}' is not an address such as 127.0.0.1:8080"))?;

        let public_url = raw
            .public_url
            .unwrap_or_else(|| "http://localhost:8080".to_owned())
            .trim_end_matches('/')
            .to_owned();
        if !(public_url.starts_with("http://") || public_url.starts_with("https://")) {
            bail!("public_url: must start with http:// or https://");
        }

        let log_format = match raw.log.format.as_deref().unwrap_or("text") {
            "text" => LogFormat::Text,
            "json" => LogFormat::Json,
            other => bail!("log.format: expected 'text' or 'json', found '{other}'"),
        };

        Ok(Self {
            listen,
            database_url: raw.database_url.filter(|s| !s.is_empty()),
            public_url,
            master_key_file: raw
                .master_key_file
                .unwrap_or_else(|| PathBuf::from("/etc/papyrus/master.key")),
            log_format,
        })
    }

    /// The database URL, required by every command that talks to PostgreSQL.
    pub fn database_url(&self) -> Result<&str> {
        self.database_url
            .as_deref()
            .ok_or_else(|| anyhow!("database_url is not set (config file or PAPYRUS_DATABASE_URL)"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn load(text: &str, env: &[(&str, &str)]) -> Result<Config> {
        let env: HashMap<String, String> = env
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        Config::from_parts(text, |k| env.get(k).cloned())
    }

    #[test]
    fn defaults_apply_without_file() {
        let c = load("", &[]).unwrap();
        assert_eq!(c.listen.to_string(), "127.0.0.1:8080");
        assert_eq!(c.public_url, "http://localhost:8080");
        assert_eq!(c.master_key_file, PathBuf::from("/etc/papyrus/master.key"));
        assert_eq!(c.log_format, LogFormat::Text);
        assert!(c.database_url().is_err());
    }

    #[test]
    fn file_values_are_read() {
        let c = load(
            r#"
            listen = "0.0.0.0:9000"
            database_url = "postgres://u:p@db/papyrus"
            public_url = "https://docs.example.com/"
            master_key_file = "/tmp/key"
            [log]
            format = "json"
            "#,
            &[],
        )
        .unwrap();
        assert_eq!(c.listen.to_string(), "0.0.0.0:9000");
        assert_eq!(c.database_url().unwrap(), "postgres://u:p@db/papyrus");
        assert_eq!(c.public_url, "https://docs.example.com");
        assert_eq!(c.log_format, LogFormat::Json);
    }

    #[test]
    fn environment_overrides_file() {
        let c = load(
            "listen = \"0.0.0.0:9000\"\n[log]\nformat = \"text\"\n",
            &[
                ("PAPYRUS_LISTEN", "127.0.0.1:7000"),
                ("PAPYRUS_DATABASE_URL", "postgres://env"),
                ("PAPYRUS_LOG_FORMAT", "json"),
                ("PAPYRUS_MASTER_KEY_FILE", "/run/key"),
                ("PAPYRUS_PUBLIC_URL", "https://x.example"),
            ],
        )
        .unwrap();
        assert_eq!(c.listen.to_string(), "127.0.0.1:7000");
        assert_eq!(c.database_url().unwrap(), "postgres://env");
        assert_eq!(c.log_format, LogFormat::Json);
        assert_eq!(c.master_key_file, PathBuf::from("/run/key"));
        assert_eq!(c.public_url, "https://x.example");
    }

    #[test]
    fn invalid_values_are_rejected() {
        assert!(load("listen = \"nope\"", &[]).is_err());
        assert!(load("public_url = \"ftp://x\"", &[]).is_err());
        assert!(load("[log]\nformat = \"xml\"", &[]).is_err());
        assert!(load("unknown_key = 1", &[]).is_err());
    }

    #[test]
    fn debug_redacts_database_url() {
        let c = load("database_url = \"postgres://u:secret@db/x\"", &[]).unwrap();
        assert!(!format!("{c:?}").contains("secret"));
    }
}
