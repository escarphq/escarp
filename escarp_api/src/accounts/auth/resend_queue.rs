// SPDX-License-Identifier: AGPL-3.0-only

use std::{num::NonZeroUsize, sync::Arc};

use sqlx::PgPool;
use tokio::sync::{
    Notify,
    mpsc::{self, error::TrySendError},
};

use crate::accounts::{EmailAddress, Username, request_verification_email};

pub(super) struct ResendRequest {
    pub(super) username: Username,
    pub(super) email: EmailAddress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ResendQueueFull;

// Requests are answered before the lookup happens, so response timing does
// not depend on whether a matching registration exists. The queue only holds
// lookups; matches are stored in the durable verification email outbox.
pub(super) struct ResendQueue {
    requests: mpsc::Sender<ResendRequest>,
}

impl ResendQueue {
    pub(super) fn start(
        pool: PgPool,
        delivery_wake: Option<Arc<Notify>>,
        capacity: NonZeroUsize,
    ) -> Self {
        let (requests, receiver) = mpsc::channel(capacity.get());
        tokio::spawn(process_requests(receiver, pool, delivery_wake));
        Self { requests }
    }

    pub(super) fn enqueue(&self, request: ResendRequest) -> Result<(), ResendQueueFull> {
        self.requests.try_send(request).map_err(|error| {
            if let TrySendError::Closed(_) = error {
                tracing::error!("verification resend worker has stopped");
            }
            ResendQueueFull
        })
    }
}

async fn process_requests(
    mut receiver: mpsc::Receiver<ResendRequest>,
    pool: PgPool,
    delivery_wake: Option<Arc<Notify>>,
) {
    while let Some(ResendRequest { username, email }) = receiver.recv().await {
        match request_verification_email(&pool, &username, &email).await {
            Ok(true) => {
                if let Some(wake) = &delivery_wake {
                    wake.notify_one();
                }
            }
            Ok(false) => {}
            Err(error) => tracing::error!(%error, "failed to queue a verification email"),
        }
    }
}
