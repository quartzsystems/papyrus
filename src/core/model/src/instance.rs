// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The instance's look and address (`branding`), and how it sends e-mail
//! (`email`). Both are stored as JSON; missing fields take their defaults.

use serde::{Deserialize, Serialize};

use crate::{Email, ValidationError};

/// The longest site URL accepted.
pub const MAX_SITE_URL_CHARS: usize = 2048;

/// How round corners are drawn: buttons, inputs, cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CornerRadius {
    None,
    /// Nearly square: the built-in look.
    #[default]
    Xs,
    Sm,
    Md,
    Lg,
}

/// The `branding` settings.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BrandingSettings {
    /// The accent colour, `#rrggbb`; none for the Papyrus green.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    pub radius: CornerRadius,
    /// Where users reach this instance, such as
    /// `https://papyrus.example.com`: links in e-mail lead there. No
    /// trailing slash.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site_url: Option<String>,
}

impl BrandingSettings {
    /// Checks the values and puts them in their stored form: the accent in
    /// lower case, the site URL trimmed and without a trailing slash.
    pub fn normalize(mut self) -> Result<Self, ValidationError> {
        if let Some(a) = &self.accent {
            let a = a.trim().to_ascii_lowercase();
            let hex = a.strip_prefix('#').unwrap_or("");
            if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(ValidationError::new(
                    "accent",
                    "must be a colour like #00d992",
                ));
            }
            self.accent = Some(a);
        }
        self.site_url = match self.site_url.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(u) => Some(site_url(u)?),
        };
        Ok(self)
    }
}

/// A site URL in its stored form, or why it is not one.
fn site_url(input: &str) -> Result<String, ValidationError> {
    let bad = |why: &str| Err(ValidationError::new("site_url", why.to_owned()));
    if input.chars().count() > MAX_SITE_URL_CHARS {
        return bad("is too long");
    }
    let lower = input.to_ascii_lowercase();
    let rest = if let Some(r) = lower.strip_prefix("https://") {
        r
    } else if let Some(r) = lower.strip_prefix("http://") {
        r
    } else {
        return bad("must start with https:// or http://");
    };
    let host = rest.split('/').next().unwrap_or("");
    if host.is_empty() || host.contains('@') {
        return bad("must name a host, such as https://papyrus.example.com");
    }
    if input.chars().any(|c| c.is_whitespace() || c.is_control()) || input.contains(['?', '#']) {
        return bad("must be an address with no spaces, query or fragment");
    }
    // The scheme and host in lower case; a path kept as given.
    let scheme_len = input.len() - rest.len();
    let path = &input[scheme_len + host.len()..];
    Ok(format!(
        "{}{}",
        &lower[..scheme_len + host.len()],
        path.trim_end_matches('/')
    ))
}

/// How the connection to the mail server is protected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmtpSecurity {
    /// Plain, then upgraded with STARTTLS, which must succeed (usually port 587).
    #[default]
    Starttls,
    /// TLS from the start (usually port 465).
    Tls,
    /// Never encrypted: only for a relay on a trusted network.
    None,
}

/// How Papyrus signs in to the mail server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmtpAuth {
    /// A user name and password.
    #[default]
    Password,
    /// No sign-in: a relay that trusts the server.
    None,
}

/// The default port, for STARTTLS.
pub const DEFAULT_SMTP_PORT: u16 = 587;

/// The `email` settings: an SMTP server Papyrus sends through.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmailSettings {
    /// E-mail is sent at all.
    pub enabled: bool,
    pub host: String,
    pub port: u16,
    pub security: SmtpSecurity,
    pub auth: SmtpAuth,
    pub username: String,
    /// The password, sealed with the `auth` instance key; never sent out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password_sealed: Option<Vec<u8>>,
    /// The address mail is sent from.
    pub from_address: String,
    /// The name shown with it, such as "Papyrus".
    pub from_name: String,
}

impl Default for EmailSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            host: String::new(),
            port: DEFAULT_SMTP_PORT,
            security: SmtpSecurity::default(),
            auth: SmtpAuth::default(),
            username: String::new(),
            password_sealed: None,
            from_address: String::new(),
            from_name: String::new(),
        }
    }
}

impl EmailSettings {
    /// Checks the values and trims them. Turned on, it must name a server, a
    /// sender and, signing in with a password, a user name and password.
    pub fn normalize(mut self) -> Result<Self, ValidationError> {
        self.host = self.host.trim().to_ascii_lowercase();
        self.username = self.username.trim().to_owned();
        self.from_name = self.from_name.trim().to_owned();
        self.from_address = self.from_address.trim().to_owned();
        if self.host.len() > 253 || self.host.chars().any(|c| c.is_whitespace() || c == '/') {
            return Err(ValidationError::new("host", "is not a host name"));
        }
        if self.port == 0 {
            return Err(ValidationError::new("port", "must be from 1 to 65535"));
        }
        if self.username.chars().count() > 254 {
            return Err(ValidationError::new("username", "is too long"));
        }
        if self.from_name.chars().count() > 100 || self.from_name.contains(['\r', '\n']) {
            return Err(ValidationError::new(
                "from_name",
                "is at most 100 characters on one line",
            ));
        }
        if !self.from_address.is_empty() {
            self.from_address = Email::parse(&self.from_address)
                .map_err(|_| ValidationError::new("from_address", "is not an e-mail address"))?
                .as_str()
                .to_owned();
        }
        if self.auth == SmtpAuth::None {
            self.username.clear();
            self.password_sealed = None;
        }
        if self.enabled {
            if self.host.is_empty() {
                return Err(ValidationError::new("host", "is needed to send e-mail"));
            }
            if self.from_address.is_empty() {
                return Err(ValidationError::new(
                    "from_address",
                    "is needed to send e-mail",
                ));
            }
            if self.auth == SmtpAuth::Password {
                if self.username.is_empty() {
                    return Err(ValidationError::new("username", "is needed to sign in"));
                }
                if self.password_sealed.is_none() {
                    return Err(ValidationError::new("password", "is needed to sign in"));
                }
            }
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn branding_normalizes_accent_and_site_url() {
        let b = BrandingSettings {
            accent: Some(" #00D992 ".into()),
            radius: CornerRadius::Md,
            site_url: Some(" HTTPS://Papyrus.Example.com/docs/ ".into()),
        }
        .normalize()
        .unwrap();
        assert_eq!(b.accent.as_deref(), Some("#00d992"));
        assert_eq!(
            b.site_url.as_deref(),
            Some("https://papyrus.example.com/docs")
        );
        for bad in [
            "papyrus.example.com",
            "ftp://x",
            "https://",
            "https://a b",
            "https://x?y",
        ] {
            let e = BrandingSettings {
                site_url: Some(bad.into()),
                ..Default::default()
            }
            .normalize()
            .unwrap_err();
            assert_eq!(e.field, "site_url", "{bad}");
        }
        assert!(
            BrandingSettings {
                accent: Some("green".into()),
                ..Default::default()
            }
            .normalize()
            .is_err()
        );
        let empty: BrandingSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(empty, BrandingSettings::default());
        assert_eq!(empty.radius, CornerRadius::Xs);
    }

    #[test]
    fn email_needs_a_server_and_sender_only_when_on() {
        let off = EmailSettings::default().normalize().unwrap();
        assert!(!off.enabled);
        let on = EmailSettings {
            enabled: true,
            ..Default::default()
        };
        assert_eq!(on.clone().normalize().unwrap_err().field, "host");
        let on = EmailSettings {
            host: "SMTP.Example.com".into(),
            from_address: "Papyrus@Example.com".into(),
            ..on
        };
        assert_eq!(on.clone().normalize().unwrap_err().field, "username");
        let on = EmailSettings {
            username: "papyrus".into(),
            ..on
        };
        assert_eq!(on.clone().normalize().unwrap_err().field, "password");
        let ok = EmailSettings {
            password_sealed: Some(vec![1, 2, 3]),
            ..on.clone()
        }
        .normalize()
        .unwrap();
        assert_eq!(ok.host, "smtp.example.com");
        assert_eq!(ok.from_address, "papyrus@example.com");
        // No sign-in drops the user name and password.
        let relay = EmailSettings {
            auth: SmtpAuth::None,
            password_sealed: Some(vec![1]),
            ..on
        }
        .normalize()
        .unwrap();
        assert!(relay.username.is_empty() && relay.password_sealed.is_none());
        assert!(
            EmailSettings {
                from_name: "a\r\nBcc: x".into(),
                ..Default::default()
            }
            .normalize()
            .is_err()
        );
    }
}
