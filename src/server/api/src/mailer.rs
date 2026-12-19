// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! Sending e-mail through the SMTP server in the `email` settings.

use std::time::Duration;

use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, header::ContentType},
    transport::smtp::authentication::Credentials,
};
use model::{EmailSettings, SmtpAuth, SmtpSecurity};

/// What the stored SMTP password is sealed to.
pub const PASSWORD_ROW: &[u8] = b"settings:email:password";

/// How long to wait on the mail server before giving up.
const TIMEOUT: Duration = Duration::from_secs(20);

/// Why a message was not sent, in words for an administrator.
#[derive(Debug, thiserror::Error)]
pub enum SendError {
    #[error("Sending e-mail is turned off.")]
    Off,
    #[error("The SMTP password could not be opened. Enter it again.")]
    Password,
    #[error("{0} is not an e-mail address.")]
    Address(String),
    #[error("The mail server refused or could not be reached: {0}")]
    Smtp(String),
}

/// A plain-text message.
pub struct Mail<'a> {
    pub to: &'a str,
    pub subject: &'a str,
    pub body: String,
}

/// Sends `mail` as the settings say.
pub async fn send(
    settings: &EmailSettings,
    key: &vault::DataKey,
    mail: Mail<'_>,
) -> Result<(), SendError> {
    if !settings.enabled {
        return Err(SendError::Off);
    }
    let from_address = settings
        .from_address
        .parse()
        .map_err(|_| SendError::Address(settings.from_address.clone()))?;
    let from = Mailbox::new(
        (!settings.from_name.is_empty()).then(|| settings.from_name.clone()),
        from_address,
    );
    let to: Mailbox = mail
        .to
        .parse()
        .map_err(|_| SendError::Address(mail.to.to_owned()))?;
    let message = Message::builder()
        .from(from)
        .to(to)
        .subject(mail.subject)
        .header(ContentType::TEXT_PLAIN)
        .body(mail.body)
        .map_err(|e| SendError::Smtp(e.to_string()))?;

    let smtp = |e: lettre::transport::smtp::Error| SendError::Smtp(e.to_string());
    let builder = match settings.security {
        SmtpSecurity::Tls => {
            AsyncSmtpTransport::<Tokio1Executor>::relay(&settings.host).map_err(smtp)?
        }
        SmtpSecurity::Starttls => {
            AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&settings.host).map_err(smtp)?
        }
        SmtpSecurity::None => {
            AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&settings.host)
        }
    }
    .port(settings.port)
    .timeout(Some(TIMEOUT));
    let builder = match (settings.auth, &settings.password_sealed) {
        (SmtpAuth::Password, Some(sealed)) => {
            let password = key
                .open(sealed, PASSWORD_ROW)
                .map_err(|_| SendError::Password)?;
            let password = String::from_utf8(password.to_vec()).map_err(|_| SendError::Password)?;
            builder.credentials(Credentials::new(settings.username.clone(), password))
        }
        (SmtpAuth::Password, None) => return Err(SendError::Password),
        (SmtpAuth::None, _) => builder,
    };
    builder.build().send(message).await.map_err(smtp)?;
    Ok(())
}
