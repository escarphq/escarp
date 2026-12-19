// SPDX-License-Identifier: AGPL-3.0-only

use super::service::IssuedPasswordReset;
use crate::{
    accounts::email_layout::{ActionEmail, render_action_email},
    mail::EmailMessage,
};

const SUBJECT: &str = "Reset your Escarp password";

pub(super) fn password_reset_message(
    issued: &IssuedPasswordReset,
    public_app_url: &str,
) -> EmailMessage {
    let link = format!(
        "{public_app_url}/reset-password#token={}",
        issued.token.as_str()
    );
    let username = &issued.username;
    let expires_at = &issued.expires_at_utc;

    let text = format!(
        "Hello {username},\n\
         \n\
         We received a request to reset the password of your Escarp account.\n\
         Open the link below to choose a new password:\n\
         \n\
         {link}\n\
         \n\
         The link expires on {expires_at} and works only once. If you did not\n\
         request this, you can ignore this email. Your password stays unchanged.\n\
         \n\
         Escarp\n"
    );
    let html = render_action_email(&ActionEmail {
        username,
        introduction: "We received a request to reset the password of your Escarp account.",
        link: &link,
        action: "Choose a new password",
        note: &format!(
            "The link expires on {expires_at} and works only once. If you did not request \
             this, you can ignore this email. Your password stays unchanged."
        ),
    });

    EmailMessage {
        recipient: issued.recipient.clone(),
        subject: SUBJECT,
        text,
        html,
    }
}
