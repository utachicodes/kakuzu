//! Server-sent events.

use bytes::Bytes;

use crate::context::Context;
use crate::error::{Error, Result};
use crate::response::Response;

/// One server-sent event.
#[derive(Debug, Clone, Default)]
pub struct SseEvent {
    event: Option<String>,
    data: String,
    id: Option<String>,
}

impl SseEvent {
    /// A data-only event.
    pub fn data(data: impl Into<String>) -> Self {
        Self {
            event: None,
            data: data.into(),
            id: None,
        }
    }

    /// A named event.
    pub fn event(name: impl Into<String>, data: impl Into<String>) -> Self {
        Self {
            event: Some(name.into()),
            data: data.into(),
            id: None,
        }
    }

    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    fn render(&self) -> Bytes {
        let mut out = String::new();
        if let Some(event) = &self.event {
            out.push_str(&format!("event: {}\n", sanitize(event)));
        }
        if let Some(id) = &self.id {
            out.push_str(&format!("id: {}\n", sanitize(id)));
        }
        for line in self.data.split('\n') {
            out.push_str(&format!("data: {}\n", line.trim_end_matches('\r')));
        }
        out.push('\n');
        Bytes::from(out)
    }
}

fn sanitize(value: &str) -> String {
    value.replace(['\r', '\n'], " ")
}

impl Context {
    /// Start a server-sent events response from a channel of events.
    ///
    /// ```rust,no_run
    /// use kakuzu::prelude::*;
    ///
    /// # fn handler() {
    /// let mut app = App::new();
    /// app.get("/clock", |c: Context| async move {
    ///     let (tx, rx) = tokio::sync::mpsc::channel(32);
    ///     tokio::spawn(async move {
    ///         for i in 0..3 {
    ///             let _ = tx.send(SseEvent::data(format!("tick {i}"))).await;
    ///         }
    ///     });
    ///     c.sse(rx)
    /// });
    /// # }
    /// ```
    ///
    /// The stream ends when the sender is dropped. Senders are
    /// responsible for heartbeats on long-lived streams: an idle
    /// stream holds the connection open with no frames.
    pub fn sse(&self, rx: tokio::sync::mpsc::Receiver<SseEvent>) -> Result<Response> {
        // Forward through a byte channel so the response body stays a
        // concrete ReceiverStream (boxed dyn streams are not Sync
        // enough for hyper's boxed body type).
        let (tx, rx2) = tokio::sync::mpsc::channel::<std::result::Result<Bytes, Error>>(32);
        tokio::spawn(async move {
            use futures_util::StreamExt;
            let mut stream = tokio_stream::wrappers::ReceiverStream::new(rx);
            while let Some(event) = stream.next().await {
                if tx.send(Ok(event.render())).await.is_err() {
                    break;
                }
            }
        });
        let res = self
            .base_response_sse()
            .stream(tokio_stream::wrappers::ReceiverStream::new(rx2));
        res.resolve()
    }

    pub(crate) fn base_response_sse(&self) -> Response {
        self.base_response()
            .content_type("text/event-stream; charset=utf-8")
            .header("cache-control", "no-cache")
            .header("connection", "keep-alive")
    }
}
