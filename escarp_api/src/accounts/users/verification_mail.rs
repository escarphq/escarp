// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::PgPool;

use super::verification::{
    EmailVerificationLimits, IssueEmailVerificationError, IssuedEmailVerification,
    RecipientHashKey, issue_email_verification,
};
use crate::{
    accounts::IdentityId,
    mail::{EmailMessage, Mailer, SendEmailError},
};

const SUBJECT: &str = "Confirm your email address for Escarp";

#[derive(Debug, Clone)]
pub struct VerificationEmailSettings {
    pub public_app_url: String,
    pub limits: EmailVerificationLimits,
    pub recipient_hash_key: RecipientHashKey,
    pub token_validity: Duration,
}

#[derive(Debug, thiserror::Error)]
pub enum SendVerificationEmailError {
    #[error(transparent)]
    Issue(#[from] IssueEmailVerificationError),
    #[error("failed to deliver the verification email")]
    Delivery(#[source] SendEmailError),
}

pub async fn send_verification_email(
    pool: &PgPool,
    mailer: &Mailer,
    user_id: IdentityId,
    settings: &VerificationEmailSettings,
) -> Result<(), SendVerificationEmailError> {
    let issued = issue_email_verification(
        pool,
        user_id,
        &settings.limits,
        &settings.recipient_hash_key,
        settings.token_validity,
    )
    .await?;
    mailer
        .send(verification_message(&issued, &settings.public_app_url))
        .await
        .map_err(SendVerificationEmailError::Delivery)
}

// The token travels in the URL fragment, which browsers never send to a
// server. Opening the link only shows a page; confirming takes a deliberate
// POST, so link scanners cannot consume tokens.
fn verification_message(issued: &IssuedEmailVerification, public_app_url: &str) -> EmailMessage {
    let link = format!(
        "{public_app_url}/verify-email#token={}",
        issued.token.as_str()
    );
    let username = &issued.username;
    let expires_at = &issued.expires_at_utc;

    let text = format!(
        "Hello {username},\n\
         \n\
         Please confirm the email address of your new Escarp account. Open the\n\
         link below and select \"Confirm email address\":\n\
         \n\
         {link}\n\
         \n\
         The link expires on {expires_at}. If you did not create an Escarp\n\
         account, you can ignore this email. The unconfirmed account will be\n\
         removed automatically.\n\
         \n\
         Escarp\n"
    );

    let username = escape_html(username);
    let link = escape_html(&link);
    let expires_at = escape_html(expires_at);
    let html = format!(
        "<!DOCTYPE html>\n\
         <html lang=\"en\">\n\
         <body style=\"margin:0;padding:24px;background:#f0f4f8;color:#161b22;\
         font-family:system-ui,-apple-system,'Segoe UI',sans-serif;line-height:1.5\">\n\
         <div style=\"max-width:520px;margin:0 auto;padding:32px;background:#ffffff;\
         border-radius:12px\">\n\
         <p style=\"margin:0 0 24px;font-size:20px;font-weight:700;color:#c2410c\">Escarp</p>\n\
         <p>Hello {username},</p>\n\
         <p>Please confirm the email address of your new Escarp account.</p>\n\
         <p style=\"margin:24px 0\"><a href=\"{link}\" style=\"display:inline-block;\
         padding:12px 20px;border-radius:8px;background:#006697;color:#ffffff;\
         font-weight:600;text-decoration:none\">Confirm email address</a></p>\n\
         <p style=\"color:#4f565f;font-size:14px\">The link expires on {expires_at}. \
         If you did not create an Escarp account, you can ignore this email. \
         The unconfirmed account will be removed automatically.</p>\n\
         </div>\n\
         </body>\n\
         </html>\n"
    );

    EmailMessage {
        recipient: issued.recipient.clone(),
        subject: SUBJECT,
        text,
        html,
    }
}

fn escape_html(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            other => escaped.push(other),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_html_special_characters() {
        assert_eq!(
            escape_html(r#"<a href="x">&'</a>"#),
            "&lt;a href=&quot;x&quot;&gt;&amp;&#39;&lt;/a&gt;"
        );
    }
}
