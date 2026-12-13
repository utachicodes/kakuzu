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
mod assets;
mod components;
mod context;
mod cookie;
mod element;
mod error;
mod handler;
mod middleware;
mod next;
mod response;
mod routing;
mod server;

pub use app::{App, Router};
pub use assets::default_stylesheet;
pub use components::{
    Alert, AlertKind, AlertProps, Badge, BadgeProps, Button, ButtonKind, ButtonProps, Card,
    CardProps, Checkbox, CheckboxProps, Container, ContainerProps, Dialog, DialogProps, Input,
    InputProps, Layout, LayoutProps, Nav, NavLink, NavLinkProps, NavProps, Radio, RadioProps,
    Select, SelectProps, Table, TableProps, Textarea, TextareaProps,
};
pub use context::Context;
pub use cookie::{Cookie, SameSite};
pub use element::{Element, IntoAttrValue, IntoElement, IntoHtml, IntoProp};
pub use error::{Error, Result};
pub use handler::{Handler, HandlerOutput, Middleware};
pub use middleware::{Cors, Logger, StaticFiles, cors, logger, static_files};
pub use next::Next;
pub use response::{Response, ResponseResultExt, StatusBuilder};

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
    pub use super::html;
    pub use super::json;
    pub use super::{
        Alert, AlertKind, AlertProps, App, Badge, BadgeProps, Button, ButtonKind, ButtonProps,
        Card, CardProps, Checkbox, CheckboxProps, Container, ContainerProps, Context, Cookie, Cors,
        Dialog, DialogProps, Element, Error, Handler, HandlerOutput, Input, InputProps,
        IntoAttrValue, IntoElement, IntoHtml, IntoProp, Layout, LayoutProps, Logger, Middleware,
        Nav, NavLink, NavLinkProps, NavProps, Next, Radio, RadioProps, Response, ResponseResultExt,
        Result, Router, SameSite, Select, SelectProps, StaticFiles, StatusBuilder, Table,
        TableProps, Textarea, TextareaProps, cors, default_stylesheet, logger, static_files,
    };
}
