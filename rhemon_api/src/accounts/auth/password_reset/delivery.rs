// SPDX-License-Identifier: AGPL-3.0-only

use std::{sync::Arc, time::Duration};

use sqlx::PgPool;
use tokio::sync::Notify;

use super::{
    mail::password_reset_message,
    repository::{self, ClaimedPasswordResetEmail},
    service::{
        IssuePasswordResetError, PasswordResetEmailSettings, REQUEST_VALIDITY, issue_password_reset,
    },
};
use crate::{
    accounts::email_outbox::{DELIVERY_LEASE, retry_delay, wait_for_requests},
    mail::{Mailer, SendEmailError},
};

const RETRY_DELAYS: [Duration; 2] = [Duration::from_secs(60), Duration::from_secs(10 * 60)];

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PasswordResetEmailDeliveries {
    pub sent: u32,
    pub retried: u32,
    pub dropped: u32,
}

enum DeliveryOutcome {
    Sent,
    Retried,
    Dropped,
}

#[derive(Debug, thiserror::Error)]
enum SendPasswordResetEmailError {
    #[error(transparent)]
    Issue(#[from] IssuePasswordResetError),
    #[error("failed to deliver the password reset email")]
    Delivery(#[source] SendEmailError),
}

pub async fn deliver_password_reset_emails(
    pool: &PgPool,
    mailer: &Mailer,
    settings: &PasswordResetEmailSettings,
) -> Result<PasswordResetEmailDeliveries, sqlx::Error> {
    let mut deliveries = PasswordResetEmailDeliveries::default();
    while let Some(claimed) =
        repository::claim_password_reset_email(pool, DELIVERY_LEASE, REQUEST_VALIDITY).await?
    {
        match deliver_claimed(pool, mailer, settings, &claimed).await? {
            DeliveryOutcome::Sent => deliveries.sent += 1,
            DeliveryOutcome::Retried => deliveries.retried += 1,
            DeliveryOutcome::Dropped => deliveries.dropped += 1,
        }
    }
    Ok(deliveries)
}

pub(super) async fn run_password_reset_email_delivery(
    pool: PgPool,
    mailer: Mailer,
    settings: PasswordResetEmailSettings,
    wake: Arc<Notify>,
) {
    while !pool.is_closed() {
        if let Err(error) = deliver_password_reset_emails(&pool, &mailer, &settings).await {
            tracing::error!(%error, "password reset email delivery stopped");
        }
        wait_for_requests(&wake).await;
    }
}

async fn send_password_reset_email(
    pool: &PgPool,
    mailer: &Mailer,
    settings: &PasswordResetEmailSettings,
    claimed: &ClaimedPasswordResetEmail,
) -> Result<(), SendPasswordResetEmailError> {
    let issued = issue_password_reset(pool, claimed, settings).await?;
    mailer
        .send(password_reset_message(&issued, &settings.public_app_url))
        .await
        .map_err(SendPasswordResetEmailError::Delivery)
}

async fn deliver_claimed(
    pool: &PgPool,
    mailer: &Mailer,
    settings: &PasswordResetEmailSettings,
    claimed: &ClaimedPasswordResetEmail,
) -> Result<DeliveryOutcome, sqlx::Error> {
    let identity_id = claimed.user_id.as_uuid();
    let attempt = claimed.attempts;
    let error = match send_password_reset_email(pool, mailer, settings, claimed).await {
        Ok(()) => {
            tracing::info!(%identity_id, attempt, "password reset email sent");
            repository::complete_password_reset_email(pool, claimed).await?;
            return Ok(DeliveryOutcome::Sent);
        }
        Err(SendPasswordResetEmailError::Issue(IssuePasswordResetError::NotPending)) => {
            repository::complete_password_reset_email(pool, claimed).await?;
            return Ok(DeliveryOutcome::Dropped);
        }
        Err(SendPasswordResetEmailError::Issue(IssuePasswordResetError::LimitReached)) => {
            tracing::info!(%identity_id, "password reset email suppressed by delivery limits");
            repository::complete_password_reset_email(pool, claimed).await?;
            return Ok(DeliveryOutcome::Dropped);
        }
        Err(error) => error,
    };

    let delay = retry_delay(&RETRY_DELAYS, attempt);
    log_delivery_failure(identity_id, attempt, &error, delay);
    match delay {
        Some(delay) => {
            repository::retry_password_reset_email(pool, claimed, delay).await?;
            Ok(DeliveryOutcome::Retried)
        }
        None => {
            repository::complete_password_reset_email(pool, claimed).await?;
            Ok(DeliveryOutcome::Dropped)
        }
    }
}

fn log_delivery_failure(
    identity_id: uuid::Uuid,
    attempt: i32,
    error: &SendPasswordResetEmailError,
    delay: Option<Duration>,
) {
    let (kind, smtp_status) = match error {
        SendPasswordResetEmailError::Delivery(error) => (error.kind(), error.smtp_status()),
        SendPasswordResetEmailError::Issue(_) => ("issue", None),
    };
    let smtp_status = smtp_status.as_deref();
    match delay {
        Some(delay) => tracing::warn!(
            %identity_id,
            attempt,
            kind,
            smtp_status,
            %error,
            retry_in_seconds = delay.as_secs(),
            "password reset email delivery failed"
        ),
        None => tracing::error!(
            %identity_id,
            attempt,
            kind,
            smtp_status,
            %error,
            "password reset email delivery failed; giving up"
        ),
    }
}
