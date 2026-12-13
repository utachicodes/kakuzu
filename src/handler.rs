use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use crate::context::Context;
use crate::error::{Error, Result};
use crate::response::Response;

/// What a handler future may resolve to.
///
/// Implemented for `Response` and for `Result<Response, E>` where
/// `E: Into<Error>`, so both of these compile as handlers:
///
/// ```rust
/// use kakuzu::prelude::*;
///
/// # let _ = |c: Context| async move { c.text("hi") };
/// # let _ = |c: Context| async move {
/// #     let id: u32 = c.param("id")?;
/// #     c.json(json!({ "id": id }))
/// # };
/// ```
pub trait HandlerOutput {
    fn into_result(self) -> Result<Response>;
}

impl HandlerOutput for Response {
    fn into_result(self) -> Result<Response> {
        Ok(self)
    }
}

impl<E: Into<Error>> HandlerOutput for std::result::Result<Response, E> {
    fn into_result(self) -> Result<Response> {
        self.map_err(Into::into)
    }
}

/// A route handler. You almost never name this trait: pass a closure
/// of the form `|c: Context| async move { ... }` to `app.get(...)`
/// and the blanket implementation applies.
///
/// The closure must return a `Response` or a
/// `Result<Response, Error>`, and its body must be `async move` so it
/// owns the `Context`.
#[diagnostic::on_unimplemented(
    message = "this is not a valid Kakuzu handler",
    label = "expected a handler closure here",
    note = "handler closures take Context by value, use an async move block, and return Response or Result<Response, Error>"
)]
pub trait Handler: Send + Sync + 'static {
    fn call_handler(&self, c: Context) -> Pin<Box<dyn Future<Output = Result<Response>> + Send>>;
}

impl<F, Fut, Out> Handler for F
where
    F: Fn(Context) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Out> + Send + 'static,
    Out: HandlerOutput,
{
    fn call_handler(&self, c: Context) -> Pin<Box<dyn Future<Output = Result<Response>> + Send>> {
        let fut = self(c);
        Box::pin(async move { fut.await.into_result() })
    }
}

/// Boxed handler stored in the route table.
pub(crate) type BoxedHandler =
    dyn Fn(Context) -> Pin<Box<dyn Future<Output = Result<Response>> + Send>> + Send + Sync;

pub(crate) fn box_handler<H: Handler>(handler: H) -> Arc<BoxedHandler> {
    Arc::new(move |c: Context| handler.call_handler(c))
}

/// Middleware: a closure of the form
/// `|c: Context, next: Next| async move { ... }`.
///
/// You almost never name this trait either. Pass the closure, or a
/// built-in like `logger()` or `cors()`, to `app.middleware(...)`.
#[diagnostic::on_unimplemented(
    message = "this is not valid Kakuzu middleware",
    label = "expected a middleware closure here",
    note = "middleware closures take Context and Next, use an async move block, and return the result of next.run(c).await"
)]
pub trait Middleware: Send + Sync + 'static {
    fn call_middleware(
        &self,
        c: Context,
        next: crate::next::Next,
    ) -> Pin<Box<dyn Future<Output = Result<Response>> + Send>>;
}

impl<F, Fut, Out> Middleware for F
where
    F: Fn(Context, crate::next::Next) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Out> + Send + 'static,
    Out: HandlerOutput,
{
    fn call_middleware(
        &self,
        c: Context,
        next: crate::next::Next,
    ) -> Pin<Box<dyn Future<Output = Result<Response>> + Send>> {
        let fut = self(c, next);
        Box::pin(async move { fut.await.into_result() })
    }
}

/// Boxed middleware stored in a chain.
pub(crate) type BoxedMiddleware = dyn Fn(Context, crate::next::Next) -> Pin<Box<dyn Future<Output = Result<Response>> + Send>>
    + Send
    + Sync;

pub(crate) fn box_middleware<M: Middleware>(mw: M) -> Arc<BoxedMiddleware> {
    Arc::new(move |c: Context, next: crate::next::Next| mw.call_middleware(c, next))
}
