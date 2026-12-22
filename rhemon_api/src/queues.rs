// SPDX-License-Identifier: AGPL-3.0-only

const DELAYED_AFTER_SECONDS: f64 = 600.0;
pub(crate) const AFTER_ONE_FAILED_ATTEMPT: i32 = 2;
pub(crate) const AFTER_REPEATED_FAILURES: i32 = 5;

macro_rules! queue_backlog_columns {
    ($due:literal) => {
        concat!(
            "count(*) AS pending,
             extract(epoch FROM now() - min(",
            $due,
            ") FILTER (WHERE ",
            $due,
            " <= now()))::float8 AS overdue_seconds,
             max(attempts) AS max_attempts,
             $1::int4 AS failing_after"
        )
    };
}

pub(crate) use queue_backlog_columns;

#[derive(Debug, Clone, Copy, PartialEq, sqlx::FromRow)]
pub(crate) struct QueueBacklog {
    pub(crate) pending: i64,
    pub(crate) overdue_seconds: Option<f64>,
    pub(crate) max_attempts: Option<i32>,
    pub(crate) failing_after: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QueueState {
    Ok,
    Delayed,
    Failing,
}

impl QueueBacklog {
    pub(crate) fn state(&self) -> QueueState {
        if self
            .max_attempts
            .is_some_and(|attempts| attempts >= self.failing_after)
        {
            return QueueState::Failing;
        }
        if self
            .overdue_seconds
            .is_some_and(|seconds| seconds > DELAYED_AFTER_SECONDS)
        {
            return QueueState::Delayed;
        }
        QueueState::Ok
    }

    pub(crate) fn overdue_whole_seconds(&self) -> Option<i64> {
        self.overdue_seconds
            .map(|seconds| seconds.max(0.0).floor() as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn backlog(overdue_seconds: Option<f64>, max_attempts: Option<i32>) -> QueueBacklog {
        QueueBacklog {
            pending: 1,
            overdue_seconds,
            max_attempts,
            failing_after: AFTER_REPEATED_FAILURES,
        }
    }

    #[test]
    fn rates_queues_by_overdue_time_and_attempts() {
        assert_eq!(backlog(None, None).state(), QueueState::Ok);
        assert_eq!(backlog(Some(600.0), Some(4)).state(), QueueState::Ok);
        assert_eq!(backlog(Some(600.5), Some(0)).state(), QueueState::Delayed);
        assert_eq!(backlog(Some(1.0), Some(5)).state(), QueueState::Failing);
        let email = QueueBacklog {
            failing_after: AFTER_ONE_FAILED_ATTEMPT,
            ..backlog(None, Some(2))
        };
        assert_eq!(email.state(), QueueState::Failing);
        assert_eq!(backlog(Some(-0.2), None).overdue_whole_seconds(), Some(0));
        assert_eq!(backlog(Some(61.9), None).overdue_whole_seconds(), Some(61));
    }
}
