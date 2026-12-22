// SPDX-License-Identifier: AGPL-3.0-only

use std::{num::NonZeroUsize, sync::Arc};

use tokio::sync::{
    Notify,
    mpsc::{self, error::TrySendError},
};

use crate::background_tasks::BackgroundTasks;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct EmailRequestQueueFull;

pub(super) struct EmailRequestQueue<R> {
    requests: mpsc::Sender<R>,
}

impl<R: Send + 'static> EmailRequestQueue<R> {
    pub(super) fn start<F, Fut>(
        tasks: &BackgroundTasks,
        name: &'static str,
        capacity: NonZeroUsize,
        delivery_wake: Option<Arc<Notify>>,
        queue_email: F,
    ) -> Self
    where
        F: Fn(R) -> Fut + Send + 'static,
        Fut: Future<Output = Result<bool, sqlx::Error>> + Send,
    {
        let (requests, mut receiver) = mpsc::channel(capacity.get());
        tasks.spawn(name, async move {
            while let Some(request) = receiver.recv().await {
                match queue_email(request).await {
                    Ok(true) => {
                        if let Some(wake) = &delivery_wake {
                            wake.notify_one();
                        }
                    }
                    Ok(false) => {}
                    Err(error) => tracing::error!(%error, "failed to queue a requested email"),
                }
            }
        });
        Self { requests }
    }

    pub(super) fn enqueue(&self, request: R) -> Result<(), EmailRequestQueueFull> {
        self.requests.try_send(request).map_err(|error| {
            if let TrySendError::Closed(_) = error {
                tracing::error!("email request worker has stopped");
            }
            EmailRequestQueueFull
        })
    }
}
