use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http::{Method, Request, Response as HttpResponse, StatusCode};
#[cfg(feature = "sse")]
use http_body_util::StreamBody;
use http_body_util::{BodyExt, Full, combinators::BoxBody};
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::app::{App, Built};
use crate::context::{Context, RequestData, decode_component};
use crate::error::{Error, Result};
use crate::next::{Endpoint, run_at};
use crate::response::{Response, ResponseBody};

impl App {
    /// Bind `0.0.0.0` on `port` and serve until ctrl-c.
    ///
    /// ```rust,no_run
    /// use kakuzu::prelude::*;
    ///
    /// # async fn run() -> Result<()> {
    /// let mut app = App::new();
    /// app.get("/", |c: Context| async move { c.text("Hello!") });
    /// app.listen(3000).await
    /// # }
    /// ```
    pub async fn listen(self, port: u16) -> Result<()> {
        let listener = TcpListener::bind(("0.0.0.0", port)).await.map_err(|e| {
            Error::with_source(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("failed to bind 0.0.0.0:{port}: {e}"),
                e,
            )
        })?;
        self.serve(listener).await
    }

    /// Serve on an existing listener until ctrl-c (graceful).
    pub async fn serve(mut self, listener: TcpListener) -> Result<()> {
        let built = self.built()?;
        serve_built(built, listener).await
    }
}

/// First pause after a failed `accept`, doubled on each consecutive
/// failure up to [`ACCEPT_BACKOFF_MAX`].
const ACCEPT_BACKOFF_MIN: Duration = Duration::from_millis(5);
const ACCEPT_BACKOFF_MAX: Duration = Duration::from_secs(1);

/// The pause after the next consecutive `accept` failure.
fn next_accept_backoff(current: Option<Duration>) -> Duration {
    match current {
        None => ACCEPT_BACKOFF_MIN,
        Some(d) => (d * 2).min(ACCEPT_BACKOFF_MAX),
    }
}

/// Errors that belong to one already-dead connection, not to the
/// listener: retry at once. Everything else (EMFILE, ENFILE, ENOBUFS,
/// ...) means the process is out of a resource, so back off instead of
/// spinning at 100% CPU.
fn is_connection_scoped_accept_error(e: &std::io::Error) -> bool {
    matches!(
        e.kind(),
        std::io::ErrorKind::ConnectionAborted
            | std::io::ErrorKind::ConnectionReset
            | std::io::ErrorKind::Interrupted
    )
}

pub(crate) async fn serve_built(built: Arc<Built>, listener: TcpListener) -> Result<()> {
    let state = Arc::new(ServerState { built });
    let mut connections: JoinSet<()> = JoinSet::new();
    let mut shutdown = std::pin::pin!(tokio::signal::ctrl_c());
    // One permit per open connection. Taking the permit *before*
    // accepting leaves excess clients in the OS accept queue.
    let permits = Arc::new(Semaphore::new(state.built.limits.max_connections));
    let mut backoff: Option<Duration> = None;

    loop {
        let permit = tokio::select! {
            _ = &mut shutdown => break,
            // Reap finished connection tasks so they do not pile up.
            Some(_) = connections.join_next(), if !connections.is_empty() => continue,
            permit = permits.clone().acquire_owned() => match permit {
                Ok(p) => p,
                Err(_) => break,
            },
        };
        tokio::select! {
            _ = &mut shutdown => break,
            accepted = listener.accept() => {
                let (stream, _peer) = match accepted {
                    Ok(x) => {
                        backoff = None;
                        x
                    }
                    Err(e) => {
                        drop(permit);
                        eprintln!("kakuzu: accept error: {e}");
                        if !is_connection_scoped_accept_error(&e) {
                            let pause = next_accept_backoff(backoff);
                            backoff = Some(pause);
                            tokio::select! {
                                _ = &mut shutdown => break,
                                _ = tokio::time::sleep(pause) => {}
                            }
                        }
                        continue;
                    }
                };
                let st = state.clone();
                connections.spawn(async move {
                    let _ = serve_connection(st, stream).await;
                    drop(permit);
                });
            }
        }
    }

    // Graceful: give in-flight connections a moment to finish.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while let Some(res) = connections.join_next().await {
        if tokio::time::Instant::now() > deadline {
            connections.abort_all();
            let _ = res;
            break;
        }
    }
    Ok(())
}

struct ServerState {
    built: Arc<Built>,
}

async fn serve_connection(
    state: Arc<ServerState>,
    stream: TcpStream,
) -> std::result::Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let limits = state.built.limits;
    // Detect HTTP/2 prior knowledge by peeking the client preface. A
    // client that connects and never sends a byte is dropped here,
    // before hyper (and its header timer) is involved.
    let mut peek = [0u8; 24];
    let is_h2 = match tokio::time::timeout(limits.header_read_timeout, stream.peek(&mut peek)).await
    {
        Ok(Ok(_)) => &peek == b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n",
        Ok(Err(_)) => false,
        Err(_elapsed) => return Ok(()),
    };
    let io = TokioIo::new(stream);
    let svc = service_fn(move |req: Request<hyper::body::Incoming>| {
        let st = state.clone();
        async move { Ok::<_, Infallible>(st.handle(req).await) }
    });
    if is_h2 {
        // HTTP/2 has no header-read timeout; ping idle peers instead and
        // drop the ones that stop answering.
        hyper::server::conn::http2::Builder::new(hyper_util::rt::TokioExecutor::new())
            .timer(hyper_util::rt::TokioTimer::new())
            .keep_alive_interval(Some(limits.header_read_timeout))
            .keep_alive_timeout(limits.header_read_timeout)
            .serve_connection(io, svc)
            .await?;
    } else {
        hyper::server::conn::http1::Builder::new()
            .timer(hyper_util::rt::TokioTimer::new())
            .header_read_timeout(limits.header_read_timeout)
            .serve_connection(io, svc)
            .with_upgrades()
            .await?;
    }
    Ok(())
}

impl ServerState {
    async fn handle(
        &self,
        req: Request<hyper::body::Incoming>,
    ) -> HttpResponse<BoxBody<Bytes, Infallible>> {
        let is_head = req.method() == Method::HEAD;
        let read = tokio::time::timeout(
            self.built.limits.read_timeout,
            collect_body(req, self.built.body_limit),
        )
        .await
        .unwrap_or_else(|_elapsed| {
            Err(Error::new(
                StatusCode::REQUEST_TIMEOUT,
                "timed out reading the request body",
            ))
        });
        let (status, headers, body) = match read {
            Ok(parts) => match dispatch(&self.built, parts).await {
                Ok(res) => res.into_parts(),
                Err(e) => error_parts(e),
            },
            Err(e) => error_parts(e),
        };
        to_http_response(status, headers, body, is_head)
    }
}

pub(crate) fn error_parts(err: Error) -> (StatusCode, http::HeaderMap, ResponseBody) {
    let (status, headers, bytes) = err.into_response_parts();
    (status, headers, ResponseBody::Bytes(bytes))
}

/// Convert a Kakuzu response into a hyper response. Shared by the
/// network server and the Tower compatibility layer.
///
/// The header map built by [`Response`](crate::Response) is moved
/// into the `http` response as-is (single-pass assembly): no second
/// map is built by re-inserting every header through a builder.
pub(crate) fn to_http_response(
    status: StatusCode,
    mut headers: http::HeaderMap,
    body: ResponseBody,
    is_head: bool,
) -> HttpResponse<BoxBody<Bytes, Infallible>> {
    let boxed: BoxBody<Bytes, Infallible> = match body {
        ResponseBody::Bytes(bytes) => {
            if is_head {
                // HEAD carries the headers a GET would, with no body.
                if !headers.contains_key(http::header::CONTENT_LENGTH) {
                    headers.insert(
                        http::header::CONTENT_LENGTH,
                        http::HeaderValue::from(bytes.len()),
                    );
                }
                Full::new(Bytes::new()).boxed()
            } else {
                Full::new(bytes).boxed()
            }
        }
        #[cfg(feature = "sse")]
        ResponseBody::Stream(rx) => {
            if is_head {
                Full::new(Bytes::new()).boxed()
            } else {
                use futures_util::StreamExt;
                let mapped = rx
                    .filter_map(|res| futures_util::future::ready(res.ok()))
                    .map(|b| Ok::<_, Infallible>(http_body::Frame::data(b)));
                BodyExt::boxed(StreamBody::new(mapped))
            }
        }
    };
    let mut response = HttpResponse::new(boxed);
    *response.status_mut() = status;
    *response.headers_mut() = headers;
    response
}

pub(crate) async fn collect_body<B>(req: Request<B>, limit: usize) -> Result<RequestData>
where
    B: http_body::Body<Data = Bytes> + Unpin + Send + 'static,
    B::Error: std::error::Error + Send + Sync + 'static,
{
    let (mut parts, mut body) = req.into_parts();
    let upgrade = parts.extensions.remove::<hyper::upgrade::OnUpgrade>();
    if let Some(len) = parts.headers.get(http::header::CONTENT_LENGTH)
        && let Ok(n) = len.to_str().unwrap_or("").parse::<usize>()
        && n > limit
    {
        return Err(Error::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            format!("request body too large ({n} bytes, limit is {limit})"),
        ));
    }
    let mut buf: Vec<u8> = Vec::new();
    loop {
        match body.frame().await {
            Some(Ok(frame)) => {
                if let Ok(data) = frame.into_data() {
                    if buf.len() + data.len() > limit {
                        return Err(Error::new(
                            StatusCode::PAYLOAD_TOO_LARGE,
                            format!("request body exceeds limit of {limit} bytes"),
                        ));
                    }
                    buf.extend_from_slice(&data);
                }
            }
            Some(Err(e)) => {
                return Err(Error::with_source(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "failed to read request body",
                    e,
                ));
            }
            None => break,
        }
    }
    let uri = parts.uri.clone();
    Ok(RequestData {
        method: parts.method,
        path: uri.path().to_string(),
        version: parts.version,
        headers: parts.headers,
        query_string: uri.query().unwrap_or("").to_string(),
        body: Bytes::from(buf),
        upgrade,
    })
}

/// Route one request through middleware to its handler.
/// Shared by the network server and the Phase 5 test client.
pub(crate) async fn dispatch(built: &Built, parts: RequestData) -> Result<Response> {
    let path = parts.path.clone();
    let method = parts.method.clone();

    let matched = built
        .by_method
        .get(&method)
        .and_then(|router| router.at(&path).ok());

    let (endpoint, params, route_pattern, chain) = match &matched {
        Some(m) => {
            let route = &built.routes[*m.value];
            let mut params: Vec<(String, String)> = m
                .params
                .iter()
                .map(|(k, v)| (k.to_string(), decode_component(v, false)))
                .collect();
            if route.bare_wildcard
                && let Some((_, v)) = params.iter().find(|(k, _)| k == "rest").cloned()
            {
                params.push(("*".to_string(), v));
            }
            (
                Endpoint::Handler(route.handler.clone()),
                params,
                route.user_pattern.clone(),
                built.routes[*m.value].chain.clone(),
            )
        }
        None => {
            let any_method = built
                .by_method
                .values()
                .any(|router| router.at(&path).is_ok());
            let (status, message) = if any_method {
                (
                    StatusCode::METHOD_NOT_ALLOWED,
                    format!("method {method} not allowed for {path}"),
                )
            } else {
                (
                    StatusCode::NOT_FOUND,
                    format!("no route for {method} {path}"),
                )
            };
            (
                Endpoint::Error(status, message),
                Vec::new(),
                path.clone(),
                built.app_chain.clone(),
            )
        }
    };

    let ctx = Context::new(parts, params, built.state.clone(), route_pattern);
    run_at(chain, 0, endpoint, ctx).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accept_backoff_doubles_and_caps() {
        let mut d = next_accept_backoff(None);
        assert_eq!(d, ACCEPT_BACKOFF_MIN);
        for _ in 0..20 {
            let next = next_accept_backoff(Some(d));
            assert!(next >= d && next <= ACCEPT_BACKOFF_MAX);
            d = next;
        }
        assert_eq!(d, ACCEPT_BACKOFF_MAX);
    }

    #[test]
    fn resource_exhaustion_is_not_connection_scoped() {
        use std::io::{Error, ErrorKind};
        assert!(is_connection_scoped_accept_error(&Error::from(
            ErrorKind::ConnectionAborted
        )));
        // EMFILE has no stable ErrorKind; it must not be retried hot.
        assert!(!is_connection_scoped_accept_error(
            &Error::from_raw_os_error(24)
        ));
        assert!(!is_connection_scoped_accept_error(&Error::from(
            ErrorKind::OutOfMemory
        )));
    }
}
