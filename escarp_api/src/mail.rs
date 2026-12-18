// SPDX-License-Identifier: AGPL-3.0-only

use std::{fs, io, time::Duration};

use lettre::{
    AsyncFileTransport, AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    address::AddressError,
    message::{Mailbox, MultiPart, SinglePart},
};

use crate::config::{MailConfig, MailTransportConfig};

const SMTP_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub struct Mailer {
    transport: Transport,
    sender: Mailbox,
}

#[derive(Clone)]
enum Transport {
    File(AsyncFileTransport<Tokio1Executor>),
    Smtp(AsyncSmtpTransport<Tokio1Executor>),
}

pub struct EmailMessage {
    pub recipient: String,
    pub subject: &'static str,
    pub text: String,
    pub html: String,
}

#[derive(Debug, thiserror::Error)]
pub enum MailerSetupError {
    #[error("ESCARP_MAIL_FROM is required when mail delivery is enabled")]
    MissingSender,
    #[error("invalid ESCARP_MAIL_FROM")]
    InvalidSender(#[source] AddressError),
    #[error("invalid ESCARP_SMTP_URL")]
    InvalidSmtpUrl(#[source] lettre::transport::smtp::Error),
    #[error("failed to create the mail file directory")]
    FileDirectory(#[source] io::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum SendEmailError {
    #[error("invalid recipient address")]
    Recipient(#[source] AddressError),
    #[error("failed to build the message")]
    Message(#[source] lettre::error::Error),
    #[error("failed to write the message file")]
    File(#[source] lettre::transport::file::Error),
    #[error("failed to deliver the message over SMTP")]
    Smtp(#[source] lettre::transport::smtp::Error),
}

impl Mailer {
    pub fn from_config(config: &MailConfig) -> Result<Option<Self>, MailerSetupError> {
        let transport = match &config.transport {
            MailTransportConfig::Disabled => return Ok(None),
            MailTransportConfig::File { directory } => {
                fs::create_dir_all(directory).map_err(MailerSetupError::FileDirectory)?;
                Transport::File(AsyncFileTransport::new(directory))
            }
            MailTransportConfig::Smtp { url } => Transport::Smtp(
                AsyncSmtpTransport::<Tokio1Executor>::from_url(url)
                    .map_err(MailerSetupError::InvalidSmtpUrl)?
                    .timeout(Some(SMTP_TIMEOUT))
                    .build(),
            ),
        };
        let sender = config
            .sender
            .as_deref()
            .ok_or(MailerSetupError::MissingSender)?
            .parse()
            .map_err(MailerSetupError::InvalidSender)?;
        Ok(Some(Self { transport, sender }))
    }

    pub async fn send(&self, message: EmailMessage) -> Result<(), SendEmailError> {
        let recipient: Mailbox = message
            .recipient
            .parse()
            .map_err(SendEmailError::Recipient)?;
        let email = Message::builder()
            .from(self.sender.clone())
            .to(recipient)
            .subject(message.subject)
            .multipart(
                MultiPart::alternative()
                    .singlepart(SinglePart::plain(message.text))
                    .singlepart(SinglePart::html(message.html)),
            )
            .map_err(SendEmailError::Message)?;

        match &self.transport {
            Transport::File(transport) => {
                transport.send(email).await.map_err(SendEmailError::File)?;
            }
            Transport::Smtp(transport) => {
                transport.send(email).await.map_err(SendEmailError::Smtp)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn smtp_config(url: &str, sender: Option<&str>) -> MailConfig {
        MailConfig {
            transport: MailTransportConfig::Smtp {
                url: url.to_owned(),
            },
            sender: sender.map(str::to_owned),
        }
    }

    #[test]
    fn builds_an_smtp_mailer_without_connecting() {
        let config = smtp_config(
            "smtps://user:secret@smtp.escarp.test:465",
            Some("Escarp <noreply@escarp.test>"),
        );

        assert!(Mailer::from_config(&config).unwrap().is_some());
    }

    #[test]
    fn disabled_delivery_has_no_mailer() {
        let config = MailConfig {
            transport: MailTransportConfig::Disabled,
            sender: None,
        };

        assert!(Mailer::from_config(&config).unwrap().is_none());
    }

    #[test]
    fn rejects_invalid_smtp_settings() {
        let invalid_url = smtp_config("smtp-relay", Some("noreply@escarp.test"));
        let invalid_sender = smtp_config("smtp://smtp.escarp.test", Some("not an address"));
        let missing_sender = smtp_config("smtp://smtp.escarp.test", None);

        assert!(matches!(
            Mailer::from_config(&invalid_url),
            Err(MailerSetupError::InvalidSmtpUrl(_))
        ));
        assert!(matches!(
            Mailer::from_config(&invalid_sender),
            Err(MailerSetupError::InvalidSender(_))
        ));
        assert!(matches!(
            Mailer::from_config(&missing_sender),
            Err(MailerSetupError::MissingSender)
        ));
    }
}
