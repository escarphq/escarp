// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
    time::Duration,
};

use axum::{
    body::Bytes,
    extract::Request,
    http::{
        HeaderMap,
        header::{CONTENT_LENGTH, CONTENT_TYPE},
    },
};
use http_body_util::BodyExt;
use serde::de::DeserializeOwned;
use tokio::{
    sync::{Semaphore, SemaphorePermit},
    time::{Instant, timeout_at},
};
use tower_http::timeout::TimeoutError;

use crate::{accounts::IdentityId, error::ApiError};

const MEMORY_BYTES: u64 = 64 * 1024 * 1024;
const MEMORY_UNIT_BYTES: u64 = 64 * 1024;
const RECEPTIONS_PER_ACCOUNT: u32 = 2;
const RECEIVE_GRACE: Duration = Duration::from_secs(10);
const MINIMUM_BYTES_PER_SECOND: u64 = 64 * 1024;
const BUSY_RETRY_AFTER: Duration = Duration::from_secs(5);
const RECEPTION_RETRY_AFTER: Duration = Duration::from_secs(1);

pub(crate) struct RequestBodies {
    memory: Semaphore,
    units: u32,
    receptions: Mutex<HashMap<IdentityId, u32>>,
}

#[must_use]
pub(crate) struct ReceivedBody<'a> {
    bytes: Bytes,
    _memory: SemaphorePermit<'a>,
}

struct Reception<'a> {
    receptions: &'a Mutex<HashMap<IdentityId, u32>>,
    account: IdentityId,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum ReceiveBodyError {
    #[error("the request body is not JSON")]
    NotJson,
    #[error("the request body is too large")]
    TooLarge,
    #[error("the request body was not received in time")]
    TimedOut,
    #[error("the request body was interrupted")]
    Interrupted,
    #[error("the account is already sending the allowed number of request bodies")]
    TooManyReceptions,
    #[error("too many request bodies are being received")]
    Busy,
}

impl RequestBodies {
    fn with_memory(memory_bytes: u64) -> Self {
        let units = u32::try_from(memory_bytes / MEMORY_UNIT_BYTES)
            .unwrap_or(u32::MAX)
            .max(1);
        Self {
            memory: Semaphore::new(units as usize),
            units,
            receptions: Mutex::new(HashMap::new()),
        }
    }

    pub(crate) async fn receive(
        &self,
        request: Request,
        account: IdentityId,
        max_bytes: usize,
    ) -> Result<ReceivedBody<'_>, ReceiveBodyError> {
        let (parts, mut body) = request.into_parts();
        if !has_json_content_type(&parts.headers) {
            return Err(ReceiveBodyError::NotJson);
        }
        let max_bytes = u64::try_from(max_bytes).unwrap_or(u64::MAX);
        if declared_length(&parts.headers).is_some_and(|declared| declared > max_bytes) {
            return Err(ReceiveBodyError::TooLarge);
        }
        let _reception = self.begin_reception(account)?;
        let mut memory = self.reserve_memory(1)?;
        let mut collected = Vec::new();
        let started = Instant::now();
        loop {
            let received = u64::try_from(collected.len()).unwrap_or(u64::MAX);
            let deadline = started + receive_time_limit(received);
            let Some(frame) = timeout_at(deadline, body.frame())
                .await
                .map_err(|_| ReceiveBodyError::TimedOut)?
            else {
                break;
            };
            let frame = frame.map_err(|error| classify_body_error(error.into_inner()))?;
            let Ok(data) = frame.into_data() else {
                continue;
            };
            if received.saturating_add(u64::try_from(data.len()).unwrap_or(u64::MAX)) > max_bytes {
                return Err(ReceiveBodyError::TooLarge);
            }
            collected.extend_from_slice(&data);
            let capacity = u64::try_from(collected.capacity()).unwrap_or(u64::MAX);
            memory.merge(self.reserve_memory(capacity.saturating_sub(memory_bytes(&memory)))?);
        }
        Ok(ReceivedBody {
            bytes: Bytes::from(collected),
            _memory: memory,
        })
    }

    fn begin_reception(&self, account: IdentityId) -> Result<Reception<'_>, ReceiveBodyError> {
        let mut receptions = self
            .receptions
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let count = receptions.entry(account).or_insert(0);
        if *count >= RECEPTIONS_PER_ACCOUNT {
            return Err(ReceiveBodyError::TooManyReceptions);
        }
        *count += 1;
        Ok(Reception {
            receptions: &self.receptions,
            account,
        })
    }

    fn reserve_memory(&self, bytes: u64) -> Result<SemaphorePermit<'_>, ReceiveBodyError> {
        let units = u32::try_from(bytes.div_ceil(MEMORY_UNIT_BYTES)).unwrap_or(u32::MAX);
        if units > self.units {
            return Err(ReceiveBodyError::Busy);
        }
        self.memory
            .try_acquire_many(units)
            .map_err(|_| ReceiveBodyError::Busy)
    }
}

impl Default for RequestBodies {
    fn default() -> Self {
        Self::with_memory(MEMORY_BYTES)
    }
}

impl ReceivedBody<'_> {
    pub(crate) fn parse_json<T: DeserializeOwned>(self, expected: &str) -> Result<T, ApiError> {
        serde_json::from_slice(&self.bytes).map_err(|_| reject_invalid_body(expected))
    }
}

impl Drop for Reception<'_> {
    fn drop(&mut self) {
        let mut receptions = self
            .receptions
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = receptions.get_mut(&self.account) {
            *count -= 1;
            if *count == 0 {
                receptions.remove(&self.account);
            }
        }
    }
}

impl ReceiveBodyError {
    pub(crate) fn reject(self, expected: &str) -> ApiError {
        match self {
            Self::NotJson | Self::Interrupted => reject_invalid_body(expected),
            Self::TooLarge => ApiError::PayloadTooLarge,
            Self::TimedOut => ApiError::RequestTimeout,
            Self::TooManyReceptions => ApiError::LimitReached {
                code: "too_many_concurrent_requests",
                message: self.to_string(),
                retry_after: RECEPTION_RETRY_AFTER,
            },
            Self::Busy => ApiError::ServiceBusy {
                retry_after: BUSY_RETRY_AFTER,
            },
        }
    }
}

pub(crate) fn reject_invalid_body(expected: &str) -> ApiError {
    ApiError::invalid_request(
        "invalid_request_body",
        format!("request body must be a JSON object with {expected}"),
    )
}

fn receive_time_limit(received_bytes: u64) -> Duration {
    RECEIVE_GRACE
        + Duration::from_millis(received_bytes.saturating_mul(1000) / MINIMUM_BYTES_PER_SECOND)
}

fn memory_bytes(permit: &SemaphorePermit<'_>) -> u64 {
    u64::try_from(permit.num_permits())
        .unwrap_or(u64::MAX)
        .saturating_mul(MEMORY_UNIT_BYTES)
}

fn has_json_content_type(headers: &HeaderMap) -> bool {
    let Some(content_type) = headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    let essence = content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    essence == "application/json"
        || essence
            .strip_prefix("application/")
            .is_some_and(|subtype| subtype.ends_with("+json"))
}

fn declared_length(headers: &HeaderMap) -> Option<u64> {
    headers
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse().ok())
}

fn classify_body_error(error: Box<dyn std::error::Error + Send + Sync>) -> ReceiveBodyError {
    if error.is::<TimeoutError>() {
        ReceiveBodyError::TimedOut
    } else {
        ReceiveBodyError::Interrupted
    }
}

#[cfg(test)]
mod tests {
    use std::{convert::Infallible, task::Poll};

    use axum::{body::Body, http::HeaderValue};
    use futures_util::stream;

    use super::*;

    const MAX_BYTES: usize = 1024 * 1024;
    const CHUNK_BYTES: usize = 64 * 1024;

    fn account() -> IdentityId {
        IdentityId::generate()
    }

    fn json_request(body: Body, length: Option<usize>) -> Request {
        let mut request = Request::new(body);
        request
            .headers_mut()
            .insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        if let Some(length) = length {
            request
                .headers_mut()
                .insert(CONTENT_LENGTH, HeaderValue::from(length));
        }
        request
    }

    fn never_ending_body() -> Body {
        Body::from_stream(stream::poll_fn(
            |_| -> Poll<Option<Result<Bytes, Infallible>>> { Poll::Pending },
        ))
    }

    fn paced_body(chunk: usize, interval: Duration, chunks: usize) -> Body {
        Body::from_stream(stream::unfold(0, move |sent| async move {
            if sent == chunks {
                return None;
            }
            tokio::time::sleep(interval).await;
            Some((
                Ok::<_, Infallible>(Bytes::from(vec![b' '; chunk])),
                sent + 1,
            ))
        }))
    }

    #[tokio::test]
    async fn receives_a_json_body() {
        let bodies = RequestBodies::default();
        let payload = br#"{"name":"Rhemon"}"#;
        let request = json_request(Body::from(payload.as_slice()), Some(payload.len()));

        let received = bodies.receive(request, account(), MAX_BYTES).await.unwrap();
        let value: serde_json::Value = received.parse_json("name").unwrap();

        assert_eq!(value["name"], "Rhemon");
    }

    #[tokio::test]
    async fn rejects_bodies_without_a_json_content_type() {
        let bodies = RequestBodies::default();
        let request = Request::new(Body::from("{}"));

        let error = bodies.receive(request, account(), MAX_BYTES).await.err();

        assert_eq!(error, Some(ReceiveBodyError::NotJson));
    }

    #[test]
    fn accepts_json_subtypes_and_parameters() {
        let mut headers = HeaderMap::new();
        for content_type in [
            "application/json; charset=utf-8",
            "Application/JSON",
            "application/merge-patch+json",
        ] {
            headers.insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
            assert!(has_json_content_type(&headers), "{content_type}");
        }
        for content_type in [
            "text/json",
            "application/jsonp",
            "application/x-www-form-urlencoded",
        ] {
            headers.insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
            assert!(!has_json_content_type(&headers), "{content_type}");
        }
    }

    #[tokio::test]
    async fn rejects_a_declared_length_above_the_limit_before_reading() {
        let bodies = RequestBodies::default();
        let request = json_request(never_ending_body(), Some(MAX_BYTES + 1));

        let error = bodies.receive(request, account(), MAX_BYTES).await.err();

        assert_eq!(error, Some(ReceiveBodyError::TooLarge));
    }

    #[tokio::test]
    async fn rejects_undeclared_bodies_above_the_limit() {
        let bodies = RequestBodies::default();
        let request = json_request(Body::from(vec![b' '; MAX_BYTES + 1]), None);

        let error = bodies.receive(request, account(), MAX_BYTES).await.err();

        assert_eq!(error, Some(ReceiveBodyError::TooLarge));
    }

    #[tokio::test(start_paused = true)]
    async fn stops_bodies_that_send_nothing_after_the_grace_period() {
        let bodies = RequestBodies::default();
        let started = Instant::now();

        let error = bodies
            .receive(
                json_request(never_ending_body(), Some(CHUNK_BYTES)),
                account(),
                MAX_BYTES,
            )
            .await
            .err();

        assert_eq!(error, Some(ReceiveBodyError::TimedOut));
        assert_eq!(started.elapsed(), RECEIVE_GRACE);
    }

    #[tokio::test(start_paused = true)]
    async fn stops_bodies_that_trickle_below_the_minimum_rate() {
        let bodies = RequestBodies::default();
        let started = Instant::now();
        let body = paced_body(1, Duration::from_secs(1), MAX_BYTES);

        let error = bodies
            .receive(json_request(body, Some(MAX_BYTES)), account(), MAX_BYTES)
            .await
            .err();

        assert_eq!(error, Some(ReceiveBodyError::TimedOut));
        assert!(started.elapsed() < RECEIVE_GRACE + Duration::from_secs(1));
    }

    #[tokio::test(start_paused = true)]
    async fn accepts_bodies_that_keep_the_minimum_rate() {
        let bodies = RequestBodies::default();
        let chunks = MAX_BYTES / CHUNK_BYTES;
        let body = paced_body(CHUNK_BYTES, Duration::from_millis(900), chunks);

        let received = bodies
            .receive(json_request(body, Some(MAX_BYTES)), account(), MAX_BYTES)
            .await
            .unwrap();

        assert_eq!(received.bytes.len(), MAX_BYTES);
    }

    #[test]
    fn grants_time_in_proportion_to_the_received_bytes() {
        assert_eq!(receive_time_limit(0), RECEIVE_GRACE);
        assert_eq!(
            receive_time_limit(8 * 1024 * 1024),
            RECEIVE_GRACE + Duration::from_secs(128)
        );
    }

    #[tokio::test]
    async fn limits_concurrent_receptions_per_account() {
        let bodies = RequestBodies::default();
        let sender = account();
        let mut pending = Vec::new();
        for _ in 0..RECEPTIONS_PER_ACCOUNT {
            let mut reception = Box::pin(bodies.receive(
                json_request(never_ending_body(), Some(16)),
                sender,
                MAX_BYTES,
            ));
            assert!(futures_util::poll!(reception.as_mut()).is_pending());
            pending.push(reception);
        }

        let limited = bodies
            .receive(json_request(Body::from("{}"), Some(2)), sender, MAX_BYTES)
            .await
            .err();
        let other = bodies
            .receive(
                json_request(Body::from("{}"), Some(2)),
                account(),
                MAX_BYTES,
            )
            .await;
        drop(pending.pop());
        let after_release = bodies
            .receive(json_request(Body::from("{}"), Some(2)), sender, MAX_BYTES)
            .await;

        assert_eq!(limited, Some(ReceiveBodyError::TooManyReceptions));
        assert!(other.is_ok());
        assert!(after_release.is_ok());
        drop(pending);
        assert!(bodies.receptions.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn reserves_memory_only_for_received_bytes() {
        let bodies = RequestBodies::with_memory(4 * MEMORY_UNIT_BYTES);
        let mut stalled = Box::pin(bodies.receive(
            json_request(never_ending_body(), Some(MAX_BYTES)),
            account(),
            MAX_BYTES,
        ));
        assert!(futures_util::poll!(stalled.as_mut()).is_pending());

        assert_eq!(bodies.memory.available_permits(), 3);
    }

    #[tokio::test]
    async fn reports_busy_instead_of_waiting_for_memory() {
        let bodies = RequestBodies::with_memory(2 * MEMORY_UNIT_BYTES);
        let large = vec![b' '; 3 * CHUNK_BYTES];

        let error = bodies
            .receive(json_request(Body::from(large), None), account(), MAX_BYTES)
            .await
            .err();
        let taken = bodies.memory.try_acquire_many(2).unwrap();
        let busy = bodies
            .receive(
                json_request(Body::from("{}"), Some(2)),
                account(),
                MAX_BYTES,
            )
            .await
            .err();

        assert_eq!(error, Some(ReceiveBodyError::Busy));
        assert_eq!(busy, Some(ReceiveBodyError::Busy));
        drop(taken);
    }

    #[tokio::test]
    async fn keeps_the_memory_until_the_body_is_parsed() {
        let bodies = RequestBodies::with_memory(4 * MEMORY_UNIT_BYTES);
        let request = json_request(Body::from("not json"), Some(8));

        let received = bodies.receive(request, account(), MAX_BYTES).await.unwrap();
        assert_eq!(bodies.memory.available_permits(), 3);
        let parsed: Result<serde_json::Value, _> = received.parse_json("anything");

        assert!(parsed.is_err());
        assert_eq!(bodies.memory.available_permits(), 4);
    }

    #[tokio::test]
    async fn reports_idle_timeouts_as_timed_out() {
        let body = tower_http::timeout::TimeoutBody::new(Duration::ZERO, never_ending_body());
        let request = json_request(Body::new(body), Some(16));

        let error = RequestBodies::default()
            .receive(request, account(), MAX_BYTES)
            .await
            .err();

        assert_eq!(error, Some(ReceiveBodyError::TimedOut));
    }
}
