//! WebSocket support over HTTP/1.1 upgrades.

use std::future::Future;

use base64::Engine;
use futures_util::{SinkExt, StreamExt};
use sha1::{Digest, Sha1};

use crate::context::Context;
use crate::error::{Error, Result};
use crate::response::Response;

type WsStream =
    tokio_tungstenite::WebSocketStream<hyper_util::rt::TokioIo<hyper::upgrade::Upgraded>>;

/// A message from a WebSocket peer.
#[derive(Debug, Clone, PartialEq)]
pub enum WsMessage {
    Text(String),
    Binary(Vec<u8>),
}

/// A connected WebSocket. Use `recv_text`/`send_text` for the common
/// text case, or `recv`/`send` for binary frames.
pub struct WebSocket {
    sink: futures_util::stream::SplitSink<WsStream, tokio_tungstenite::tungstenite::Message>,
    stream: futures_util::stream::SplitStream<WsStream>,
}

impl WebSocket {
    /// Next text message (binary frames decoded lossily), or `None`
    /// when the peer closes or the connection ends.
    pub async fn recv_text(&mut self) -> Option<String> {
        match self.recv().await? {
            Ok(WsMessage::Text(t)) => Some(t),
            Ok(WsMessage::Binary(b)) => Some(String::from_utf8_lossy(&b).into_owned()),
            Err(_) => None,
        }
    }

    /// Send a text message.
    pub async fn send_text(&mut self, text: impl Into<String>) -> Result<()> {
        self.send(WsMessage::Text(text.into())).await
    }

    /// Next message of any kind.
    pub async fn recv(&mut self) -> Option<Result<WsMessage>> {
        loop {
            match self.stream.next().await? {
                Ok(tokio_tungstenite::tungstenite::Message::Text(t)) => {
                    return Some(Ok(WsMessage::Text(t.to_string())));
                }
                Ok(tokio_tungstenite::tungstenite::Message::Binary(b)) => {
                    return Some(Ok(WsMessage::Binary(b.to_vec())));
                }
                Ok(tokio_tungstenite::tungstenite::Message::Ping(ping)) => {
                    let _ = self
                        .sink
                        .send(tokio_tungstenite::tungstenite::Message::Pong(ping))
                        .await;
                    continue;
                }
                Ok(tokio_tungstenite::tungstenite::Message::Close(_)) => return None,
                Ok(_) => continue,
                Err(e) => {
                    return Some(Err(Error::internal(format!(
                        "websocket receive failed: {e}"
                    ))));
                }
            }
        }
    }

    /// Send a message of any kind.
    pub async fn send(&mut self, message: WsMessage) -> Result<()> {
        let msg = match message {
            WsMessage::Text(t) => tokio_tungstenite::tungstenite::Message::Text(t.into()),
            WsMessage::Binary(b) => tokio_tungstenite::tungstenite::Message::Binary(b.into()),
        };
        self.sink
            .send(msg)
            .await
            .map_err(|e| Error::internal(format!("websocket send failed: {e}")))
    }

    /// Send a close frame.
    pub async fn close(&mut self) -> Result<()> {
        self.sink
            .send(tokio_tungstenite::tungstenite::Message::Close(None))
            .await
            .map_err(|e| Error::internal(format!("websocket close failed: {e}")))
    }
}

fn compute_accept(key: &str) -> String {
    let mut hasher = Sha1::new();
    hasher.update(key.as_bytes());
    hasher.update(b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    base64::engine::general_purpose::STANDARD.encode(hasher.finalize())
}

impl Context {
    /// Upgrade this connection to a WebSocket and run `on_socket`
    /// with the connected socket in a background task. The handler
    /// returns the 101 response immediately; authorization or other
    /// checks should happen before calling this (for example in
    /// middleware, or by checking headers/cookies here first).
    ///
    /// ```rust,no_run
    /// use kakuzu::prelude::*;
    /// # fn app() {
    /// let mut app = App::new();
    /// app.get("/ws", |c: Context| async move {
    ///     c.web_socket(|mut ws: WebSocket| async move {
    ///         while let Some(Ok(msg)) = ws.recv().await {
    ///             let _ = ws.send(msg).await;
    ///         }
    ///     })
    /// });
    /// # }
    /// ```
    pub fn web_socket<F, Fut>(&self, on_socket: F) -> Result<Response>
    where
        F: FnOnce(WebSocket) -> Fut + Send + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        let key = self
            .header("sec-websocket-key")
            .ok_or_else(|| {
                Error::bad_request("missing Sec-WebSocket-Key header (not a websocket request)")
            })?
            .to_string();
        let upgrade = self.upgrade.lock().unwrap().take().ok_or_else(|| {
            Error::bad_request(
                "websocket upgrade is not available on this connection (needs HTTP/1.1)",
            )
        })?;
        let accept = compute_accept(&key);

        tokio::spawn(async move {
            match upgrade.await {
                Ok(io) => {
                    // Hyper already completed the HTTP upgrade and our
                    // 101 response; take the raw socket as a server-side
                    // WebSocket without a second HTTP handshake.
                    let stream = tokio_tungstenite::WebSocketStream::from_raw_socket(
                        hyper_util::rt::TokioIo::new(io),
                        tokio_tungstenite::tungstenite::protocol::Role::Server,
                        None,
                    )
                    .await;
                    let (sink, stream) = stream.split();
                    on_socket(WebSocket { sink, stream }).await;
                }
                Err(e) => eprintln!("kakuzu: websocket upgrade failed: {e}"),
            }
        });

        Ok(Response::new()
            .status_u16(101)
            .header("upgrade", "websocket")
            .header("connection", "Upgrade")
            .header("sec-websocket-accept", accept))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accept_key_matches_rfc_example() {
        // RFC 6455 section 1.3 example.
        assert_eq!(
            compute_accept("dGhlIHNhbXBsZSBub25jZQ=="),
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );
    }
}
