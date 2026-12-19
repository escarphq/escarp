// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::PgPool;

use super::verification::{
    EmailVerificationLimits, IssueEmailVerificationError, IssuedEmailVerification,
    RecipientHashKey, issue_email_verification,
};
use crate::{
    accounts::{
        IdentityId,
        email_layout::{ActionEmail, render_action_email},
    },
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

    let html = render_action_email(&ActionEmail {
        username,
        introduction: "Please confirm the email address of your new Escarp account.",
        link: &link,
        action: "Confirm email address",
        note: &format!(
            "The link expires on {expires_at}. If you did not create an Escarp account, you can \
             ignore this email. The unconfirmed account will be removed automatically."
        ),
    });

    EmailMessage {
        recipient: issued.recipient.clone(),
        subject: SUBJECT,
        text,
        html,
    }
}
