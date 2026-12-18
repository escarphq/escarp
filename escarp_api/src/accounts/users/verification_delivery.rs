// SPDX-License-Identifier: AGPL-3.0-only

use std::{sync::Arc, time::Duration};

use sqlx::PgPool;
use tokio::sync::Notify;

use super::{
    EmailAddress,
    repository::{self, ClaimedVerificationEmail},
    verification::IssueEmailVerificationError,
    verification_mail::{
        SendVerificationEmailError, VerificationEmailSettings, send_verification_email,
    },
};
use crate::{accounts::Username, mail::Mailer};

// Must exceed one delivery attempt, including the SMTP timeout.
const DELIVERY_LEASE: Duration = Duration::from_secs(5 * 60);
const RETRY_DELAYS: [Duration; 3] = [
    Duration::from_secs(60),
    Duration::from_secs(10 * 60),
    Duration::from_secs(60 * 60),
];
const POLL_INTERVAL: Duration = Duration::from_secs(10);

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct VerificationEmailDeliveries {
    pub sent: u32,
    pub retried: u32,
    pub dropped: u32,
}

enum DeliveryOutcome {
    Sent,
    Retried,
    Dropped,
}

pub async fn request_verification_email(
    pool: &PgPool,
    username: &Username,
    email: &EmailAddress,
) -> Result<bool, sqlx::Error> {
    repository::request_pending_verification_email(pool, username, email).await
}

// Delivery is at least once: a worker that stops between sending and
// completing the row sends again after the lease. Every attempt is counted by
// the delivery limits, so retries cannot exceed them.
pub async fn deliver_verification_emails(
    pool: &PgPool,
    mailer: &Mailer,
    settings: &VerificationEmailSettings,
) -> Result<VerificationEmailDeliveries, sqlx::Error> {
    let mut deliveries = VerificationEmailDeliveries::default();
    while let Some(claimed) = repository::claim_verification_email(pool, DELIVERY_LEASE).await? {
        match deliver_claimed(pool, mailer, settings, &claimed).await? {
            DeliveryOutcome::Sent => deliveries.sent += 1,
            DeliveryOutcome::Retried => deliveries.retried += 1,
            DeliveryOutcome::Dropped => deliveries.dropped += 1,
        }
    }
    Ok(deliveries)
}

pub async fn run_verification_email_delivery(
    pool: PgPool,
    mailer: Mailer,
    settings: VerificationEmailSettings,
    wake: Arc<Notify>,
) {
    while !pool.is_closed() {
        if let Err(error) = deliver_verification_emails(&pool, &mailer, &settings).await {
            tracing::error!(%error, "verification email delivery stopped");
        }
        tokio::select! {
            () = wake.notified() => {}
            () = tokio::time::sleep(POLL_INTERVAL) => {}
        }
    }
}

async fn deliver_claimed(
    pool: &PgPool,
    mailer: &Mailer,
    settings: &VerificationEmailSettings,
    claimed: &ClaimedVerificationEmail,
) -> Result<DeliveryOutcome, sqlx::Error> {
    let identity_id = claimed.user_id.as_uuid();
    let attempt = claimed.attempts;
    let error = match send_verification_email(pool, mailer, claimed.user_id, settings).await {
        Ok(()) => {
            tracing::info!(%identity_id, attempt, "verification email sent");
            repository::complete_verification_email(pool, claimed).await?;
            return Ok(DeliveryOutcome::Sent);
        }
        Err(SendVerificationEmailError::Issue(IssueEmailVerificationError::NotPending)) => {
            repository::complete_verification_email(pool, claimed).await?;
            return Ok(DeliveryOutcome::Dropped);
        }
        Err(SendVerificationEmailError::Issue(IssueEmailVerificationError::LimitReached)) => {
            tracing::info!(%identity_id, "verification email suppressed by delivery limits");
            repository::complete_verification_email(pool, claimed).await?;
            return Ok(DeliveryOutcome::Dropped);
        }
        Err(error) => error,
    };

    let retry_delay = usize::try_from(attempt)
        .ok()
        .and_then(|attempt| RETRY_DELAYS.get(attempt.checked_sub(1)?))
        .copied();
    log_delivery_failure(identity_id, attempt, &error, retry_delay);
    match retry_delay {
        Some(delay) => {
            repository::retry_verification_email(pool, claimed, delay).await?;
            Ok(DeliveryOutcome::Retried)
        }
        None => {
            repository::complete_verification_email(pool, claimed).await?;
            Ok(DeliveryOutcome::Dropped)
        }
    }
}

// Transport errors can quote the recipient address or the server reply, so
// only their classification and status code are logged.
fn log_delivery_failure(
    identity_id: uuid::Uuid,
    attempt: i32,
    error: &SendVerificationEmailError,
    retry_delay: Option<Duration>,
) {
    let (kind, smtp_status) = match error {
        SendVerificationEmailError::Delivery(error) => (error.kind(), error.smtp_status()),
        SendVerificationEmailError::Issue(_) => ("issue", None),
    };
    let smtp_status = smtp_status.as_deref();
    match retry_delay {
        Some(delay) => tracing::warn!(
            %identity_id,
            attempt,
            kind,
            smtp_status,
            %error,
            retry_in_seconds = delay.as_secs(),
            "verification email delivery failed"
        ),
        None => tracing::error!(
            %identity_id,
            attempt,
            kind,
            smtp_status,
            %error,
            "verification email delivery failed; giving up"
        ),
    }
}
