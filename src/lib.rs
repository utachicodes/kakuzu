#![forbid(unsafe_code)]
//! Kakuzu: write Rust like you write Hono.
//!
//! ```rust
//! use kakuzu::prelude::*;
//!
//! # fn configure() {
//! let mut app = App::new();
//! app.get("/", |c: Context| async move { c.text("Hello!") });
//! # }
//! ```

mod app;
mod context;
mod error;
mod handler;
mod next;
mod response;
mod routing;
mod server;

pub use app::{App, Router};
pub use context::Context;
pub use error::{Error, Result};
pub use handler::{Handler, HandlerOutput, Middleware};
pub use next::Next;
pub use response::{Response, ResponseResultExt, StatusBuilder};

/// Re-export serde_json::json so `use kakuzu::prelude::*` gives you `json!`.
pub use serde_json::json;

pub mod prelude {
    pub use super::json;
    pub use super::{
        App, Context, Error, Handler, HandlerOutput, Middleware, Next, Response, ResponseResultExt,
        Result, Router, StatusBuilder,
    };
}
