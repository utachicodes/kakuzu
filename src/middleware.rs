//! Built-in middleware: logger, CORS, static files.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::time::Instant;

use crate::context::Context;
use crate::error::{Error, Result};
use crate::handler::Middleware;
use crate::next::Next;
use crate::response::Response;
use crate::static_file as sf;

/// Request logger middleware. Dependency-free: one line per request
/// to stdout via `println!`.
///
/// For errors with a 5xx status the internal detail (the message and
/// the `source` chain) is also written to stderr, since clients only
/// see `internal server error`.
///
/// ```rust,no_run
/// use kakuzu::prelude::*;
/// # fn app() {
/// let mut app = App::new();
/// app.middleware(logger());
/// # }
/// ```
pub fn logger() -> Logger {
    Logger
}

/// See [`logger`].
pub struct Logger;

impl Middleware for Logger {
    fn call_middleware(
        &self,
        c: Context,
        next: Next,
    ) -> Pin<Box<dyn Future<Output = Result<Response>> + Send>> {
        Box::pin(async move {
            let start = Instant::now();
            let method = c.method().clone();
            let path = c.path().to_string();
            let res = next.run(c).await;
            let elapsed = start.elapsed();
            match &res {
                Ok(r) => println!("{method} {path} {} {elapsed:?}", r.status().as_u16()),
                Err(e) => {
                    println!("{method} {path} {} {elapsed:?}", e.status().as_u16());
                    if let Some(detail) = format_server_error(&method, &path, e) {
                        eprintln!("{detail}");
                    }
                }
            }
            res
        })
    }
}

/// Format the internal detail of a 5xx error for the server log, or
/// `None` for non-5xx errors (whose message is already client-visible).
fn format_server_error(method: &http::Method, path: &str, e: &Error) -> Option<String> {
    if !e.status().is_server_error() {
        return None;
    }
    let mut out = format!("{method} {path} error: {}", e.message());
    let mut src = std::error::Error::source(e);
    while let Some(s) = src {
        out.push_str(&format!("\n  caused by: {s}"));
        src = s.source();
    }
    Some(out)
}

/// CORS middleware with explicit defaults.
///
/// Defaults: any origin (`*`), methods
/// `GET, POST, PUT, PATCH, DELETE, HEAD, OPTIONS`, any requested
/// headers echoed, max age 3600 seconds, credentials off.
/// The permissive origin default is convenient for public APIs and
/// wrong for credentialed browser apps: set
/// `.allow_origin("https://example.com")` and
/// `.allow_credentials(true)` explicitly there.
///
/// Credentialed CORS needs an explicit origin list. With the wildcard
/// (`allow_origin("*")`, also the default), `*` is sent literally and
/// `Access-Control-Allow-Credentials` is never added, even if
/// `allow_credentials(true)` is set: the request `Origin` is never
/// reflected. `Vary: Origin` is sent whenever the policy is not
/// exactly `*`.
///
/// ```rust,no_run
/// use kakuzu::prelude::*;
/// # fn app() {
/// let mut app = App::new();
/// app.middleware(cors().allow_origin("https://example.com"));
/// # }
/// ```
pub fn cors() -> Cors {
    Cors {
        origins: vec!["*".to_string()],
        methods: vec![
            "GET".into(),
            "POST".into(),
            "PUT".into(),
            "PATCH".into(),
            "DELETE".into(),
            "HEAD".into(),
            "OPTIONS".into(),
        ],
        headers: None,
        credentials: false,
        max_age_secs: 3600,
    }
}

/// See [`cors`].
pub struct Cors {
    origins: Vec<String>,
    methods: Vec<String>,
    headers: Option<Vec<String>>,
    credentials: bool,
    max_age_secs: u64,
}

impl Cors {
    /// Allow one origin (or `"*"`). Replaces the default list.
    pub fn allow_origin(mut self, origin: impl Into<String>) -> Self {
        self.origins = vec![origin.into()];
        self
    }

    /// Allow a list of origins.
    pub fn allow_origins(mut self, origins: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.origins = origins.into_iter().map(Into::into).collect();
        self
    }

    pub fn allow_methods(mut self, methods: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.methods = methods.into_iter().map(Into::into).collect();
        self
    }

    /// Fixed allowed-headers list. Default echoes the request's
    /// `Access-Control-Request-Headers`.
    pub fn allow_headers(mut self, headers: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.headers = Some(headers.into_iter().map(Into::into).collect());
        self
    }

    pub fn allow_credentials(mut self, on: bool) -> Self {
        self.credentials = on;
        self
    }

    pub fn max_age_secs(mut self, secs: u64) -> Self {
        self.max_age_secs = secs;
        self
    }

    /// True when the policy is exactly `["*"]`: the response does not
    /// depend on the request `Origin`, so `Vary: Origin` is not needed.
    fn is_plain_wildcard(&self) -> bool {
        self.origins.len() == 1 && self.origins[0] == "*"
    }

    /// `*` is only ever sent literally. A wildcard never reflects the
    /// request `Origin`, so `allow_origin("*")` plus
    /// `allow_credentials(true)` cannot grant credentialed access to
    /// every site (browsers reject `*` together with credentials).
    fn allowed_origin(&self, origin: Option<&str>) -> Option<String> {
        let origin = origin?;
        if self.origins.iter().any(|o| o == "*") {
            Some("*".to_string())
        } else if self.origins.iter().any(|o| o == origin) {
            Some(origin.to_string())
        } else {
            None
        }
    }

    fn add_headers(&self, mut res: Response, origin: Option<&str>) -> Response {
        if let Some(allowed) = self.allowed_origin(origin) {
            let wildcard = allowed == "*";
            res = res.header("access-control-allow-origin", allowed);
            // Credentials are only valid with an explicit origin.
            if self.credentials && !wildcard {
                res = res.header("access-control-allow-credentials", "true");
            }
        }
        // The answer depends on `Origin` unless the policy is a bare
        // `*`; tell shared caches so a response without CORS headers
        // (disallowed or absent origin) is not served to an allowed one.
        if !self.is_plain_wildcard() {
            // Append, so a `Vary` already set by the handler survives.
            res.headers_mut()
                .append(http::header::VARY, http::HeaderValue::from_static("Origin"));
        }
        res
    }
}

impl Middleware for Cors {
    fn call_middleware(
        &self,
        c: Context,
        next: Next,
    ) -> Pin<Box<dyn Future<Output = Result<Response>> + Send>> {
        let origins = self.origins.clone();
        let methods = self.methods.clone();
        let headers_cfg = self.headers.clone();
        let credentials = self.credentials;
        let max_age = self.max_age_secs;
        Box::pin(async move {
            let origin = c.header("origin").map(|s| s.to_string());
            let is_preflight = c.method() == http::Method::OPTIONS
                && origin.is_some()
                && c.header("access-control-request-method").is_some();

            let cors = Cors {
                origins,
                methods,
                headers: headers_cfg,
                credentials,
                max_age_secs: max_age,
            };

            if is_preflight {
                let mut res = Response::new().status_u16(204);
                res = cors.add_headers(res, origin.as_deref());
                res = res.header("access-control-allow-methods", cors.methods.join(", "));
                let req_headers = c
                    .header("access-control-request-headers")
                    .map(|s| s.to_string());
                let allow_headers = match &cors.headers {
                    Some(h) => h.join(", "),
                    None => req_headers.unwrap_or_default(),
                };
                if !allow_headers.is_empty() {
                    res = res.header("access-control-allow-headers", allow_headers);
                }
                res = res.header("access-control-max-age", cors.max_age_secs.to_string());
                return res.resolve();
            }

            // Error results (handler `Err`, 404/405, deferred build
            // errors) become the standard error response first, so the
            // CORS headers are present and browsers expose the real error.
            let res = match next.run(c).await.and_then(Response::resolve) {
                Ok(r) => r,
                Err(e) => Response::from_error(e),
            };
            cors.add_headers(res, origin.as_deref()).resolve()
        })
    }
}

/// Static file middleware. Serves files from a directory.
///
/// Files are streamed from disk in bounded chunks, never buffered whole.
/// Responses carry a weak `ETag` and `Last-Modified`; `If-None-Match` /
/// `If-Modified-Since` get `304 Not Modified`, and a single
/// `Range: bytes=...` gets `206 Partial Content` (or `416`). Multi-range
/// and malformed `Range` headers are ignored and the whole file is sent.
/// Hidden paths are not served unless [`StaticFiles::dotfiles`] is set.
///
/// ```rust,no_run
/// use kakuzu::prelude::*;
/// # fn app() {
/// let mut app = App::new();
/// app.middleware(static_files("public"));
/// app.middleware(static_files("assets").prefix("/assets"));
/// # }
/// ```
pub fn static_files(root: impl Into<PathBuf>) -> StaticFiles {
    StaticFiles {
        root: root.into(),
        prefix: "/".to_string(),
        cache_max_age_secs: 3600,
        dotfiles: false,
    }
}

/// See [`static_files`].
pub struct StaticFiles {
    root: PathBuf,
    prefix: String,
    cache_max_age_secs: u64,
    dotfiles: bool,
}

impl StaticFiles {
    /// Only serve under this URL prefix, e.g. `/assets`.
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        let p = prefix.into();
        self.prefix = if p.starts_with('/') {
            p
        } else {
            format!("/{p}")
        };
        self.prefix = self.prefix.trim_end_matches('/').to_string();
        if self.prefix.is_empty() {
            self.prefix = "/".to_string();
        }
        self
    }

    /// `Cache-Control: public, max-age=<secs>` value. Default 3600.
    pub fn cache_max_age_secs(mut self, secs: u64) -> Self {
        self.cache_max_age_secs = secs;
        self
    }

    /// Serve hidden paths (any component starting with `.`, such as
    /// `.well-known/`). Default `false`: such requests fall through to
    /// normal routing so `.env`, `.git/config` and friends are never
    /// exposed by accident. A symlink that resolves to a hidden path
    /// inside the root is treated the same way.
    pub fn dotfiles(mut self, allow: bool) -> Self {
        self.dotfiles = allow;
        self
    }
}

impl Middleware for StaticFiles {
    fn call_middleware(
        &self,
        c: Context,
        next: Next,
    ) -> Pin<Box<dyn Future<Output = Result<Response>> + Send>> {
        let root = self.root.clone();
        let prefix = self.prefix.clone();
        let cache_max_age_secs = self.cache_max_age_secs;
        let dotfiles = self.dotfiles;
        Box::pin(async move {
            let method_ok = c.method() == http::Method::GET || c.method() == http::Method::HEAD;
            if !method_ok {
                return next.run(c).await;
            }
            let path = c.path().to_string();
            let rel = if prefix == "/" {
                path.trim_start_matches('/').to_string()
            } else if path == prefix {
                String::new()
            } else if let Some(rest) = path.strip_prefix(&format!("{prefix}/")) {
                rest.to_string()
            } else {
                return next.run(c).await;
            };
            if rel.is_empty() {
                return next.run(c).await;
            }

            // Decode percent-encoding, then canonicalize and verify the
            // result stays inside the root. Traversal attempts fall
            // through to normal routing (usually a 404).
            let rel_decoded = crate::context::decode_component(&rel, false);
            let root_canon = match root.canonicalize() {
                Ok(r) => r,
                Err(_) => return next.run(c).await,
            };
            if !dotfiles && has_hidden_component(&rel_decoded) {
                return next.run(c).await;
            }
            let candidate = root_canon.join(&rel_decoded);
            let canon = match candidate.canonicalize() {
                Ok(p) => p,
                Err(_) => return next.run(c).await,
            };
            if !canon.starts_with(&root_canon) || !canon.is_file() {
                return next.run(c).await;
            }
            // A symlink may resolve to a hidden path inside the root.
            if !dotfiles
                && canon
                    .strip_prefix(&root_canon)
                    .ok()
                    .and_then(|r| r.to_str())
                    .is_none_or(has_hidden_component)
            {
                return next.run(c).await;
            }

            let mut file = match tokio::fs::File::open(&canon).await {
                Ok(f) => f,
                Err(_) => return next.run(c).await,
            };
            let meta = match file.metadata().await {
                Ok(m) if m.is_file() => m,
                _ => return next.run(c).await,
            };
            let len = meta.len();
            let mtime = meta.modified().ok();
            let etag = mtime.map(|m| sf::etag(len, m));
            let last_modified = mtime.map(sf::unix_secs);

            let mut res = Response::new().header(
                "cache-control",
                format!("public, max-age={cache_max_age_secs}"),
            );
            if let Some(e) = &etag {
                res = res.header("etag", e);
            }
            if let Some(t) = last_modified {
                res = res.header("last-modified", sf::http_date(t));
            }

            // Conditional request: If-None-Match wins over If-Modified-Since.
            let not_modified = if let Some(inm) = c.header("if-none-match") {
                etag.as_deref()
                    .is_some_and(|e| sf::if_none_match_hit(inm, e))
            } else if let Some(ims) = c.header("if-modified-since") {
                match (sf::parse_http_date(ims), last_modified) {
                    (Some(since), Some(lm)) => lm <= since,
                    _ => false,
                }
            } else {
                false
            };
            if not_modified {
                return res.status_u16(304).resolve();
            }

            res = res
                .content_type(mime_for(&canon))
                .header("accept-ranges", "bytes");

            // Single-range requests (GET only). If-Range is honored only
            // for an HTTP date equal to Last-Modified: our ETag is weak,
            // and If-Range needs a strong comparison.
            let is_get = c.method() == http::Method::GET;
            let if_range_ok = match c.header("if-range") {
                None => true,
                Some(v) => matches!(
                    (sf::parse_http_date(v), last_modified),
                    (Some(a), Some(b)) if a == b
                ),
            };
            let outcome = match c.header("range") {
                Some(r) if is_get && if_range_ok => sf::parse_range(r, len),
                _ => sf::RangeOutcome::Full,
            };
            match outcome {
                sf::RangeOutcome::Unsatisfiable => res
                    .status_u16(416)
                    .header("content-range", format!("bytes */{len}"))
                    .header("content-length", "0")
                    .resolve(),
                sf::RangeOutcome::Partial(start, end) => {
                    if tokio::io::AsyncSeekExt::seek(&mut file, std::io::SeekFrom::Start(start))
                        .await
                        .is_err()
                    {
                        return next.run(c).await;
                    }
                    let n = end - start + 1;
                    res.status_u16(206)
                        .header("content-range", format!("bytes {start}-{end}/{len}"))
                        .header("content-length", n.to_string())
                        .body_file(sf::FileBody::new(file, n))
                        .resolve()
                }
                sf::RangeOutcome::Full => res
                    .status_u16(200)
                    .header("content-length", len.to_string())
                    .body_file(sf::FileBody::new(file, len))
                    .resolve(),
            }
        })
    }
}

/// True when any `/`- or `\`-separated component starts with `.`
/// (this also covers `.` and `..`).
fn has_hidden_component(rel: &str) -> bool {
    rel.split(['/', '\\']).any(|part| part.starts_with('.'))
}

fn mime_for(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "txt" => "text/plain; charset=utf-8",
        "md" => "text/markdown; charset=utf-8",
        "wasm" => "application/wasm",
        "pdf" => "application/pdf",
        "xml" => "application/xml",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod log_tests {
    use super::*;

    #[test]
    fn server_error_detail_includes_message_and_source_chain() {
        let io = std::io::Error::other("connection refused");
        let e = Error::with_source(
            http::StatusCode::INTERNAL_SERVER_ERROR,
            "db: query failed",
            io,
        );
        let out = format_server_error(&http::Method::GET, "/x", &e).unwrap();
        assert_eq!(
            out,
            "GET /x error: db: query failed\n  caused by: connection refused"
        );
    }

    #[test]
    fn client_errors_are_not_detailed() {
        let e = Error::bad_request("name is required");
        assert!(format_server_error(&http::Method::GET, "/x", &e).is_none());
    }
}
