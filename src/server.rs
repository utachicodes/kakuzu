use std::convert::Infallible;
use std::sync::Arc;

use bytes::Bytes;
use http::{Method, Request, Response as HttpResponse, StatusCode};
use http_body_util::{BodyExt, Full};
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;

use crate::app::{App, Built};
use crate::context::{Context, RequestData, decode_component};
use crate::error::{Error, Result};
use crate::next::{Endpoint, run_at};
use crate::response::Response;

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

pub(crate) async fn serve_built(built: Arc<Built>, listener: TcpListener) -> Result<()> {
    let state = Arc::new(ServerState { built });
    let mut connections: JoinSet<()> = JoinSet::new();
    let mut shutdown = std::pin::pin!(tokio::signal::ctrl_c());

    loop {
        tokio::select! {
            _ = &mut shutdown => break,
            accepted = listener.accept() => {
                let (stream, _peer) = match accepted {
                    Ok(x) => x,
                    Err(e) => {
                        eprintln!("kakuzu: accept error: {e}");
                        continue;
                    }
                };
                let st = state.clone();
                connections.spawn(async move {
                    let _ = serve_connection(st, stream).await;
                });
            }
        }
    }

    // Graceful: give in-flight connections a moment to finish.
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(5);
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
    // Detect HTTP/2 prior knowledge by peeking the client preface.
    let mut peek = [0u8; 24];
    let is_h2 = match stream.peek(&mut peek).await {
        Ok(_) => &peek == b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n",
        Err(_) => false,
    };
    let io = TokioIo::new(stream);
    let svc = service_fn(move |req: Request<hyper::body::Incoming>| {
        let st = state.clone();
        async move { Ok::<_, Infallible>(st.handle(req).await) }
    });
    if is_h2 {
        hyper::server::conn::http2::Builder::new(hyper_util::rt::TokioExecutor::new())
            .serve_connection(io, svc)
            .await?;
    } else {
        hyper::server::conn::http1::Builder::new()
            .serve_connection(io, svc)
            .await?;
    }
    Ok(())
}

impl ServerState {
    async fn handle(&self, req: Request<hyper::body::Incoming>) -> HttpResponse<Full<Bytes>> {
        let is_head = req.method() == Method::HEAD;
        let (status, headers, body) = match collect_body(req, self.built.body_limit).await {
            Ok(parts) => match dispatch(&self.built, parts).await {
                Ok(res) => res.into_parts(),
                Err(e) => e.into_response_parts(),
            },
            Err(e) => e.into_response_parts(),
        };
        let mut builder = HttpResponse::builder().status(status);
        for (name, value) in headers.iter() {
            builder = builder.header(name, value);
        }
        let body = if is_head {
            // HEAD carries the headers a GET would, with no body.
            if !headers.contains_key(http::header::CONTENT_LENGTH) {
                builder = builder.header(
                    http::header::CONTENT_LENGTH,
                    http::HeaderValue::from(body.len()),
                );
            }
            Bytes::new()
        } else {
            body
        };
        match builder.body(Full::new(body)) {
            Ok(r) => r,
            Err(_) => HttpResponse::new(Full::new(Bytes::from(
                r#"{"error":"internal server error"}"#,
            ))),
        }
    }
}

async fn collect_body(req: Request<hyper::body::Incoming>, limit: usize) -> Result<RequestData> {
    let (parts, mut body) = req.into_parts();
    if let Some(len) = parts.headers.get(http::header::CONTENT_LENGTH) {
        if let Ok(n) = len.to_str().unwrap_or("").parse::<usize>() {
            if n > limit {
                return Err(Error::new(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    format!("request body too large ({n} bytes, limit is {limit})"),
                ));
            }
        }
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
            if route.bare_wildcard {
                if let Some((_, v)) = params.iter().find(|(k, _)| k == "rest").cloned() {
                    params.push(("*".to_string(), v));
                }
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
