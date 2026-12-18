// SPDX-License-Identifier: AGPL-3.0-only

use std::num::NonZeroUsize;

use sqlx::PgPool;
use tokio::sync::mpsc::{self, error::TrySendError};

use crate::{
    accounts::{
        EmailAddress, IdentityId, IssueEmailVerificationError, SendVerificationEmailError,
        Username, VerificationEmailSettings, find_pending_registration, send_verification_email,
    },
    mail::Mailer,
};

pub(super) enum VerificationMailJob {
    Registered(IdentityId),
    Resend {
        username: Username,
        email: EmailAddress,
    },
}

// Requests are answered before any lookup or delivery happens, so response
// timing does not depend on whether an account or address exists. A single
// worker bounds concurrent deliveries; a full queue drops new jobs.
pub(super) struct VerificationMailQueue {
    jobs: mpsc::Sender<VerificationMailJob>,
}

impl VerificationMailQueue {
    pub(super) fn start(
        pool: PgPool,
        mailer: Mailer,
        settings: VerificationEmailSettings,
        capacity: NonZeroUsize,
    ) -> Self {
        let (jobs, receiver) = mpsc::channel(capacity.get());
        tokio::spawn(process_jobs(receiver, pool, mailer, settings));
        Self { jobs }
    }

    pub(super) fn enqueue(&self, job: VerificationMailJob) {
        match self.jobs.try_send(job) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                tracing::warn!("verification email queue is full; request dropped");
            }
            Err(TrySendError::Closed(_)) => {
                tracing::error!("verification email worker has stopped; request dropped");
            }
        }
    }
}

async fn process_jobs(
    mut receiver: mpsc::Receiver<VerificationMailJob>,
    pool: PgPool,
    mailer: Mailer,
    settings: VerificationEmailSettings,
) {
    while let Some(job) = receiver.recv().await {
        process_job(&pool, &mailer, &settings, job).await;
    }
}

async fn process_job(
    pool: &PgPool,
    mailer: &Mailer,
    settings: &VerificationEmailSettings,
    job: VerificationMailJob,
) {
    let user_id = match job {
        VerificationMailJob::Registered(user_id) => user_id,
        VerificationMailJob::Resend { username, email } => {
            match find_pending_registration(pool, &username, &email).await {
                Ok(Some(user_id)) => user_id,
                Ok(None) => return,
                Err(error) => {
                    tracing::error!(%error, "failed to look up a pending registration");
                    return;
                }
            }
        }
    };

    let identity_id = user_id.as_uuid();
    match send_verification_email(pool, mailer, user_id, settings).await {
        Ok(()) => tracing::info!(%identity_id, "verification email sent"),
        Err(SendVerificationEmailError::Issue(IssueEmailVerificationError::NotPending)) => {}
        Err(SendVerificationEmailError::Issue(IssueEmailVerificationError::LimitReached)) => {
            tracing::info!(%identity_id, "verification email suppressed by delivery limits");
        }
        // Only the top-level error is logged: transport errors may quote the
        // recipient address.
        Err(error) => tracing::error!(%identity_id, %error, "verification email failed"),
    }
}
