use std::sync::Arc;

use crate::context::Context;
use crate::error::Result;
use crate::handler::{BoxedHandler, BoxedMiddleware};
use crate::response::Response;

/// The endpoint a middleware chain eventually reaches.
#[derive(Clone)]
pub(crate) enum Endpoint {
    Handler(Arc<BoxedHandler>),
    /// 404 or 405 fallback. Runs through middleware so the logger
    /// sees it and user middleware can customize it.
    Error(http::StatusCode, String),
}

/// Handle passed to middleware. `next.run(c).await` runs the rest of
/// the chain: the next middleware, or the handler at the end.
///
/// ```rust
/// use kakuzu::prelude::*;
///
/// # let _ = |c: Context, next: Next| async move {
/// #     let start = std::time::Instant::now();
/// #     let res = next.run(c).await;
/// #     println!("took {:?}", start.elapsed());
/// #     res
/// # };
/// ```
pub struct Next {
    pub(crate) chain: Arc<Vec<Arc<BoxedMiddleware>>>,
    pub(crate) index: usize,
    pub(crate) endpoint: Endpoint,
}

impl Next {
    /// Run the rest of the chain with this context.
    pub async fn run(self, c: Context) -> Result<Response> {
        run_at(self.chain.clone(), self.index, self.endpoint, c).await
    }
}

pub(crate) async fn run_at(
    chain: Arc<Vec<Arc<BoxedMiddleware>>>,
    index: usize,
    endpoint: Endpoint,
    c: Context,
) -> Result<Response> {
    if index < chain.len() {
        let mw = chain[index].clone();
        let next = Next {
            chain,
            index: index + 1,
            endpoint,
        };
        mw(c, next).await
    } else {
        match endpoint {
            Endpoint::Handler(handler) => handler(c).await,
            Endpoint::Error(status, message) => {
                let err = if status == http::StatusCode::NOT_FOUND {
                    crate::Error::not_found(message)
                } else {
                    crate::Error::new(status, message)
                };
                Err(err)
            }
        }
    }
}
