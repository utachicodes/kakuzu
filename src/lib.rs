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
mod cookie;
mod error;
mod handler;
mod middleware;
mod next;
mod response;
mod routing;
mod server;

pub use app::{App, Router};
pub use context::Context;
pub use cookie::{Cookie, SameSite};
pub use error::{Error, Result};
pub use handler::{Handler, HandlerOutput, Middleware};
pub use middleware::{Cors, Logger, StaticFiles, cors, logger, static_files};
pub use next::Next;
pub use response::{Response, ResponseResultExt, StatusBuilder};

/// Re-export serde_json::json so `use kakuzu::prelude::*` gives you `json!`.
pub use serde_json::json;

pub mod prelude {
    pub use super::json;
    pub use super::{
        App, Context, Cookie, Cors, Error, Handler, HandlerOutput, Logger, Middleware, Next,
        Response, ResponseResultExt, Result, Router, SameSite, StaticFiles, StatusBuilder, cors,
        logger, static_files,
    };
}
