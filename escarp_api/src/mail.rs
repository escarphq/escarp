// SPDX-License-Identifier: AGPL-3.0-only

use std::{fs, io, time::Duration};

use lettre::{
    AsyncFileTransport, AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    address::AddressError,
    message::{Mailbox, MultiPart, SinglePart},
};

use crate::config::{MailConfig, MailTransportConfig};

const SMTP_TIMEOUT: Duration = Duration::from_secs(10);
// The verification email outbox lease must stay longer than this.
const SMTP_SEND_TIMEOUT: Duration = Duration::from_secs(60);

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
    #[error("SMTP delivery timed out")]
    SmtpTimeout,
}

// Safe to log: unlike the error sources, neither the kind nor the SMTP status
// code contains addresses, message content, server replies or credentials.
impl SendEmailError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Recipient(_) => "invalid_recipient",
            Self::Message(_) => "invalid_message",
            Self::File(_) => "file",
            Self::SmtpTimeout => "smtp_timeout",
            Self::Smtp(error) if error.is_timeout() => "smtp_timeout",
            Self::Smtp(error) if error.is_tls() => "smtp_tls",
            Self::Smtp(error) if error.is_transient() => "smtp_transient",
            Self::Smtp(error) if error.is_permanent() => "smtp_permanent",
            Self::Smtp(error) if error.is_response() || error.is_client() => "smtp_protocol",
            Self::Smtp(_) => "smtp_connection",
        }
    }

    pub fn smtp_status(&self) -> Option<String> {
        match self {
            Self::Smtp(error) => error.status().map(|code| code.to_string()),
            _ => None,
        }
    }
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
                send_over_smtp(transport, email, SMTP_SEND_TIMEOUT).await?;
            }
        }
        Ok(())
    }
}

// The transport's own timeout only bounds connecting; without this limit a
// server that stops responding would stall delivery indefinitely.
async fn send_over_smtp(
    transport: &AsyncSmtpTransport<Tokio1Executor>,
    email: Message,
    limit: Duration,
) -> Result<(), SendEmailError> {
    tokio::time::timeout(limit, transport.send(email))
        .await
        .map_err(|_| SendEmailError::SmtpTimeout)?
        .map_err(SendEmailError::Smtp)?;
    Ok(())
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

    #[tokio::test]
    async fn classifies_smtp_failures_without_exposing_the_recipient() {
        let mailer = Mailer::from_config(&smtp_config(
            "smtp://127.0.0.1:1",
            Some("noreply@escarp.example"),
        ))
        .unwrap()
        .unwrap();

        let error = mailer
            .send(EmailMessage {
                recipient: "jane@example.com".to_owned(),
                subject: "Test",
                text: "Test".to_owned(),
                html: "<p>Test</p>".to_owned(),
            })
            .await
            .unwrap_err();

        assert_eq!(error.kind(), "smtp_connection");
        assert_eq!(error.smtp_status(), None);
        assert!(!error.to_string().contains("jane@example.com"));
    }

    #[tokio::test]
    async fn bounds_deliveries_to_unresponsive_smtp_servers() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let (_silent_connection, _) = listener.accept().await.unwrap();
            tokio::time::sleep(Duration::from_secs(30)).await;
        });
        let transport = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous("127.0.0.1")
            .port(port)
            .timeout(Some(SMTP_TIMEOUT))
            .build();
        let email = Message::builder()
            .from("noreply@escarp.example".parse().unwrap())
            .to("jane@example.com".parse().unwrap())
            .subject("Test")
            .body("Test".to_owned())
            .unwrap();

        let error = send_over_smtp(&transport, email, Duration::from_millis(200))
            .await
            .unwrap_err();
        server.abort();

        assert_eq!(error.kind(), "smtp_timeout");
    }
}
