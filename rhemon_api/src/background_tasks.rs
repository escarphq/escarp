// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    future::Future,
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError},
};

use futures_util::future::select_all;
use tokio::task::{AbortHandle, JoinHandle};

#[derive(Clone, Default)]
pub struct BackgroundTasks(Arc<Registry>);

#[derive(Default)]
struct Registry {
    unsupervised: Mutex<Vec<(&'static str, JoinHandle<()>)>>,
    running: Mutex<Vec<AbortHandle>>,
    stopped: OnceLock<&'static str>,
}

impl BackgroundTasks {
    pub fn spawn(&self, name: &'static str, task: impl Future<Output = ()> + Send + 'static) {
        let handle = tokio::spawn(task);
        lock(&self.0.running).push(handle.abort_handle());
        lock(&self.0.unsupervised).push((name, handle));
    }

    pub fn stopped_task(&self) -> Option<&'static str> {
        self.0.stopped.get().copied()
    }

    pub async fn supervise(&self) -> &'static str {
        let tasks = std::mem::take(&mut *lock(&self.0.unsupervised));
        if tasks.is_empty() {
            return std::future::pending().await;
        }
        let (names, handles): (Vec<_>, Vec<_>) = tasks.into_iter().unzip();
        let (outcome, index, _) = select_all(handles).await;
        let name = names[index];
        match outcome {
            Ok(()) => tracing::error!(task = name, "a background task ended unexpectedly"),
            Err(error) if error.is_panic() => {
                tracing::error!(task = name, "a background task panicked");
            }
            Err(error) => tracing::error!(task = name, %error, "a background task stopped"),
        }
        self.0.stopped.get_or_init(|| name)
    }

    pub fn abort_all(&self) {
        for task in lock(&self.0.running).drain(..) {
            task.abort();
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[tokio::test]
    async fn reports_a_task_that_returns() {
        let tasks = BackgroundTasks::default();
        tasks.spawn("waiting", std::future::pending());
        tasks.spawn("returning", async {});

        assert_eq!(tasks.supervise().await, "returning");
        assert_eq!(tasks.stopped_task(), Some("returning"));
        tasks.abort_all();
    }

    #[tokio::test]
    async fn reports_a_task_that_panics() {
        let tasks = BackgroundTasks::default();
        tasks.spawn("waiting", std::future::pending());
        tasks.spawn("panicking", async {
            tokio::time::sleep(Duration::from_millis(10)).await;
            panic!("stopped");
        });

        assert_eq!(tasks.supervise().await, "panicking");
        assert_eq!(tasks.stopped_task(), Some("panicking"));
        tasks.abort_all();
    }

    #[tokio::test(start_paused = true)]
    async fn keeps_running_while_every_task_runs() {
        let tasks = BackgroundTasks::default();
        tasks.spawn("waiting", std::future::pending());

        let supervised = tokio::time::timeout(Duration::from_secs(3600), tasks.supervise()).await;

        assert!(supervised.is_err());
        assert_eq!(tasks.stopped_task(), None);
        tasks.abort_all();
    }

    #[tokio::test]
    async fn aborts_running_tasks() {
        let tasks = BackgroundTasks::default();
        let (sender, receiver) = tokio::sync::oneshot::channel::<()>();
        tasks.spawn("holding", async move {
            let _sender = sender;
            std::future::pending::<()>().await;
        });

        tasks.abort_all();

        assert!(receiver.await.is_err());
    }
}
