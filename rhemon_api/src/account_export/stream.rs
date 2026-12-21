// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use axum::body::{Body, Bytes};
use futures_util::stream;
use serde::Serialize;
use tokio::{
    sync::mpsc,
    time::{Instant, timeout},
};

const PART_BYTES: usize = 64 * 1024;
const QUEUED_PARTS: usize = 1;
const SLOW_CLIENT_GRACE: Duration = Duration::from_secs(30);
const MINIMUM_BYTES_PER_SECOND: u64 = 32 * 1024;

enum ExportPart {
    Data(Bytes),
    End,
}

#[derive(Debug, thiserror::Error)]
#[error("the export was interrupted")]
struct ExportInterrupted;

#[derive(Debug, thiserror::Error)]
pub(super) enum SendError {
    #[error("the client disconnected")]
    Disconnected,
    #[error("the client reads too slowly")]
    TooSlow,
}

pub(super) struct ExportWriter {
    parts: mpsc::Sender<ExportPart>,
    buffer: Vec<u8>,
    sent_bytes: u64,
    waited: Duration,
}

pub(super) fn open_export() -> (ExportWriter, Body) {
    let (sender, receiver) = mpsc::channel(QUEUED_PARTS);
    let writer = ExportWriter {
        parts: sender,
        buffer: Vec::new(),
        sent_bytes: 0,
        waited: Duration::ZERO,
    };
    (writer, stream_parts(receiver))
}

fn stream_parts(receiver: mpsc::Receiver<ExportPart>) -> Body {
    Body::from_stream(stream::unfold(Some(receiver), |receiver| async move {
        let mut receiver = receiver?;
        match receiver.recv().await {
            Some(ExportPart::Data(bytes)) => Some((Ok(bytes), Some(receiver))),
            Some(ExportPart::End) => None,
            None => Some((Err(ExportInterrupted), None)),
        }
    }))
}

impl ExportWriter {
    pub(super) fn push_raw(&mut self, json: &str) {
        self.buffer.extend_from_slice(json.as_bytes());
    }

    pub(super) fn push_value(
        &mut self,
        value: &(impl Serialize + ?Sized),
    ) -> Result<(), serde_json::Error> {
        serde_json::to_writer(&mut self.buffer, value)
    }

    pub(super) async fn send_full_parts(&mut self) -> Result<(), SendError> {
        if self.buffer.len() < PART_BYTES {
            return Ok(());
        }
        self.send_buffer().await
    }

    pub(super) async fn finish(mut self) -> Result<(), SendError> {
        self.send(ExportPart::End).await
    }

    pub(super) fn disconnection(&self) -> impl Future<Output = ()> + use<> {
        let parts = self.parts.clone();
        async move { parts.closed().await }
    }

    pub(super) async fn send_buffer(&mut self) -> Result<(), SendError> {
        let mut remaining = Bytes::from(std::mem::take(&mut self.buffer));
        while !remaining.is_empty() {
            let part = remaining.split_to(remaining.len().min(PART_BYTES));
            let part_bytes = u64::try_from(part.len()).unwrap_or(u64::MAX);
            self.send(ExportPart::Data(part)).await?;
            self.sent_bytes = self.sent_bytes.saturating_add(part_bytes);
        }
        Ok(())
    }

    async fn send(&mut self, part: ExportPart) -> Result<(), SendError> {
        let allowed =
            SLOW_CLIENT_GRACE + Duration::from_secs(self.sent_bytes / MINIMUM_BYTES_PER_SECOND);
        let started = Instant::now();
        timeout(allowed.saturating_sub(self.waited), self.parts.send(part))
            .await
            .map_err(|_| SendError::TooSlow)?
            .map_err(|_| SendError::Disconnected)?;
        self.waited += started.elapsed();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use http_body_util::BodyExt;

    use super::*;

    #[tokio::test]
    async fn splits_the_export_into_bounded_parts() {
        let (mut writer, mut body) = open_export();
        let text = "a".repeat(PART_BYTES * 2);
        let sending = tokio::spawn(async move {
            writer.push_value(&text).unwrap();
            writer.send_buffer().await.unwrap();
            writer.finish().await
        });

        let mut sizes = Vec::new();
        while let Some(frame) = body.frame().await {
            sizes.push(frame.unwrap().into_data().unwrap().len());
        }
        assert_eq!(sizes, [PART_BYTES, PART_BYTES, 2]);
        assert!(sending.await.unwrap().is_ok());
    }

    #[tokio::test]
    async fn an_unfinished_export_ends_with_an_error() {
        let (mut writer, body) = open_export();
        writer.push_raw("{");
        writer.send_buffer().await.unwrap();
        drop(writer);

        assert!(body.collect().await.is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn gives_up_on_a_client_that_stops_reading() {
        let (mut writer, _body) = open_export();
        let started = Instant::now();
        writer.push_raw(&"a".repeat(PART_BYTES * 2));

        assert!(matches!(
            writer.send_full_parts().await,
            Err(SendError::TooSlow)
        ));
        assert!(started.elapsed() < SLOW_CLIENT_GRACE * 2);
    }

    #[tokio::test(start_paused = true)]
    async fn gives_up_on_a_client_that_reads_too_slowly() {
        let (mut writer, mut body) = open_export();
        let reading = tokio::spawn(async move {
            while let Some(Ok(_)) = body.frame().await {
                tokio::time::sleep(SLOW_CLIENT_GRACE / 3).await;
            }
        });
        writer.push_raw(&"a".repeat(PART_BYTES * 100));

        assert!(matches!(
            writer.send_full_parts().await,
            Err(SendError::TooSlow)
        ));
        drop(writer);
        reading.await.unwrap();
    }

    #[tokio::test]
    async fn notices_a_client_that_disconnects() {
        let (writer, body) = open_export();
        let disconnection = writer.disconnection();
        drop(body);
        disconnection.await;

        assert!(matches!(
            writer.finish().await,
            Err(SendError::Disconnected)
        ));
    }
}
