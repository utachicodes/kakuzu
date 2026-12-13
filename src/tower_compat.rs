//! Tower compatibility: run a Kakuzu `App` as a `tower::Service` so
//! Tower layers (timeout, trace, limits) can wrap the whole app.
//! Behind the `tower-compat` feature; Tower is never a core dependency.

use std::convert::Infallible;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context as TaskContext, Poll};

use bytes::Bytes;
use http::{Method, Request, Response as HttpResponse};
use http_body_util::combinators::BoxBody;

use crate::app::{App, Built};
use crate::error::Result;
use crate::server::{collect_body, dispatch, error_parts, to_http_response};

/// A Kakuzu app adapted to `tower::Service`. Wrap it with
/// `tower::ServiceBuilder` layers, or call it with `ServiceExt::oneshot` in tests.
pub struct TowerService {
    built: Arc<Built>,
}

impl App {
    /// Consume the app and return it as a Tower service.
    pub fn into_tower_service(self) -> Result<TowerService> {
        Ok(TowerService {
            built: self.built_arc()?,
        })
    }
}

impl<B> tower::Service<Request<B>> for TowerService
where
    B: http_body::Body<Data = Bytes> + Unpin + Send + 'static,
    B::Error: std::error::Error + Send + Sync + 'static,
{
    type Response = HttpResponse<BoxBody<Bytes, Infallible>>;
    type Error = Infallible;
    type Future =
        Pin<Box<dyn Future<Output = std::result::Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(
        &mut self,
        _cx: &mut TaskContext<'_>,
    ) -> Poll<std::result::Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, req: Request<B>) -> Self::Future {
        let built = self.built.clone();
        Box::pin(async move {
            let is_head = req.method() == Method::HEAD;
            let (status, headers, body) = match collect_body(req, built.body_limit).await {
                Ok(parts) => match dispatch(&built, parts).await {
                    Ok(res) => res.into_parts(),
                    Err(e) => error_parts(e),
                },
                Err(e) => error_parts(e),
            };
            Ok(to_http_response(status, headers, body, is_head))
        })
    }
}
