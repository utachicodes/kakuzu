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
#![doc(
    html_logo_url = "https://kakuzu.utachi.website/icon.svg",
    html_favicon_url = "https://kakuzu.utachi.website/icon.svg"
)]

mod app;
mod assets;
pub mod auth;
mod components;
mod context;
mod cookie;
mod element;
mod error;
mod handler;
mod middleware;
mod next;
mod plugin;
mod response;
mod routing;
mod server;
#[cfg(feature = "sse")]
mod sse;
mod static_file;
mod test_client;
#[cfg(feature = "tower-compat")]
mod tower_compat;
pub mod validation;
#[cfg(feature = "ws")]
mod ws;

pub use app::{App, Router};
pub use assets::{default_stylesheet, islands_script};
pub use auth::{CsrfConfig, RequireSession, SessionCookie, constant_time_eq, require_session};
pub use components::{
    Alert, AlertKind, AlertProps, Badge, BadgeProps, Button, ButtonKind, ButtonProps, Card,
    CardProps, Checkbox, CheckboxProps, Container, ContainerProps, Counter, CounterProps, Dialog,
    DialogProps, Input, InputProps, Layout, LayoutProps, Nav, NavLink, NavLinkProps, NavProps,
    Radio, RadioProps, Select, SelectProps, Table, TableProps, Textarea, TextareaProps,
};
pub use context::Context;
pub use cookie::{Cookie, SameSite};
pub use element::{Element, IntoAttrValue, IntoElement, IntoHtml, IntoProp};
pub use error::{Error, Result};
pub use handler::{Handler, HandlerOutput, Middleware};
pub use middleware::{Cors, Logger, StaticFiles, cors, logger, static_files};
pub use next::Next;
pub use plugin::Plugin;
pub use response::{Response, ResponseResultExt, StatusBuilder};
#[cfg(feature = "sse")]
pub use sse::SseEvent;
pub use test_client::{TestRequestBuilder, TestResponse};
#[cfg(feature = "tower-compat")]
pub use tower_compat::TowerService;
pub use validation::Validate;
#[cfg(feature = "ws")]
pub use ws::{WebSocket, WebSocketOptions, WsMessage};

/// Build an `Element` tree from JSX-like markup.
///
/// ```rust
/// use kakuzu::prelude::*;
/// let el = html! { <p class="intro">{ "Hello" }</p> };
/// assert_eq!(el.to_string(), r#"<p class="intro">Hello</p>"#);
/// ```
pub use kakuzu_macros::html;

/// Re-export serde_json::json so `use kakuzu::prelude::*` gives you `json!`.
pub use serde_json::json;

pub mod prelude {
    #[cfg(feature = "sse")]
    pub use super::SseEvent;
    pub use super::html;
    pub use super::json;
    pub use super::{
        Alert, AlertKind, AlertProps, App, Badge, BadgeProps, Button, ButtonKind, ButtonProps,
        Card, CardProps, Checkbox, CheckboxProps, Container, ContainerProps, Context, Cookie, Cors,
        Counter, CounterProps, CsrfConfig, Dialog, DialogProps, Element, Error, Handler,
        HandlerOutput, Input, InputProps, IntoAttrValue, IntoElement, IntoHtml, IntoProp, Layout,
        LayoutProps, Logger, Middleware, Nav, NavLink, NavLinkProps, NavProps, Next, Plugin, Radio,
        RadioProps, RequireSession, Response, ResponseResultExt, Result, Router, SameSite, Select,
        SelectProps, SessionCookie, StaticFiles, StatusBuilder, Table, TableProps,
        TestRequestBuilder, TestResponse, Textarea, TextareaProps, Validate, constant_time_eq,
        cors, default_stylesheet, islands_script, logger, require_session, static_files,
    };
    #[cfg(feature = "ws")]
    pub use super::{WebSocket, WebSocketOptions, WsMessage};
}
