use bytes::Bytes;
use http::{HeaderMap, HeaderValue, StatusCode};

use crate::element::IntoHtml;
use crate::error::Error;

/// An owned HTTP response: status, headers, body.
///
/// Build one from a [`Context`](crate::Context) with `c.text(...)`,
/// `c.json(...)`, or `c.html(...)`, then chain `.status(...)` and
/// `.header(...)` as needed.
///
/// # Examples
///
/// ```rust
/// use kakuzu::Response;
///
/// let res = Response::new().status_u16(201).text("created");
/// assert_eq!(res.status().as_u16(), 201);
/// ```
#[derive(Debug)]
pub struct Response {
    status: StatusCode,
    headers: HeaderMap,
    body: Bytes,
    deferred_error: Option<Error>,
}

impl Response {
    /// An empty 200 response. Chain `.text(...)`, `.json(...)`, etc.
    pub fn new() -> Self {
        Self {
            status: StatusCode::OK,
            headers: HeaderMap::new(),
            body: Bytes::new(),
            deferred_error: None,
        }
    }

    pub(crate) fn with_headers(headers: HeaderMap) -> Self {
        Self {
            status: StatusCode::OK,
            headers,
            body: Bytes::new(),
            deferred_error: None,
        }
    }

    /// The HTTP status code.
    pub fn status(&self) -> StatusCode {
        self.status
    }

    /// Set the status code.
    pub fn status_code(mut self, status: impl Into<StatusCode>) -> Self {
        self.status = status.into();
        self
    }

    /// Set the status code from a `u16` like `201`.
    pub fn status_u16(self, code: u16) -> Self {
        match StatusCode::from_u16(code) {
            Ok(s) => self.status_code(s),
            Err(_) => self.fail(Error::internal(format!("invalid status code {code}"))),
        }
    }

    /// Add or replace a header.
    pub fn header(mut self, name: impl AsRef<str>, value: impl AsRef<str>) -> Self {
        match parse_header(name.as_ref(), value.as_ref()) {
            Ok((n, v)) => {
                self.headers.insert(n, v);
            }
            Err(e) => return self.fail(e),
        }
        self
    }

    /// Set the Content-Type header.
    pub fn content_type(mut self, value: impl AsRef<str>) -> Self {
        match HeaderValue::try_from(value.as_ref()) {
            Ok(v) => {
                self.headers.insert(http::header::CONTENT_TYPE, v);
            }
            Err(e) => {
                return self.fail(Error::internal(format!("invalid content type: {e}")));
            }
        }
        self
    }

    /// Set a text body. Content-Type defaults to `text/plain; charset=utf-8`
    /// unless one was already set.
    pub fn text(mut self, body: impl Into<String>) -> Self {
        self.set_default_content_type("text/plain; charset=utf-8");
        self.body = Bytes::from(body.into());
        self
    }

    /// Set an HTML body from a string or a rendered component.
    /// Content-Type defaults to `text/html; charset=utf-8` unless
    /// one was already set.
    pub fn html(mut self, body: impl IntoHtml) -> Self {
        self.set_default_content_type("text/html; charset=utf-8");
        self.body = Bytes::from(body.into_html());
        self
    }

    /// Serialize a value as the JSON body.
    ///
    /// Serialization failure becomes a 500 error response at dispatch
    /// time, never a panic.
    pub fn json<T: serde::Serialize>(mut self, value: T) -> Self {
        match serde_json::to_vec(&value) {
            Ok(bytes) => {
                self.headers.insert(
                    http::header::CONTENT_TYPE,
                    HeaderValue::from_static("application/json"),
                );
                self.body = Bytes::from(bytes);
            }
            Err(e) => {
                return self.fail(Error::with_source(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("failed to serialize JSON response: {e}"),
                    e,
                ));
            }
        }
        self
    }

    /// Append a `Set-Cookie` header. Multiple cookies per response work.
    pub fn cookie(mut self, cookie: crate::cookie::Cookie) -> Self {
        match HeaderValue::try_from(cookie.to_header_value()) {
            Ok(v) => {
                self.headers.append(http::header::SET_COOKIE, v);
            }
            Err(e) => {
                return self.fail(Error::internal(format!("invalid cookie: {e}")));
            }
        }
        self
    }

    /// Set a raw byte body.
    pub fn body_bytes(mut self, body: impl Into<Bytes>) -> Self {
        self.body = body.into();
        self
    }

    /// Response headers.
    pub fn headers(&self) -> &HeaderMap {
        &self.headers
    }

    /// Mutable response headers.
    pub fn headers_mut(&mut self) -> &mut HeaderMap {
        &mut self.headers
    }

    /// The body bytes.
    pub fn body(&self) -> &Bytes {
        &self.body
    }

    /// A redirect response. Defaults to 302 Found.
    pub fn redirect(url: impl AsRef<str>) -> Self {
        Self::redirect_with_status(url, StatusCode::FOUND)
    }

    /// A redirect response with an explicit status.
    pub fn redirect_with_status(url: impl AsRef<str>, status: StatusCode) -> Self {
        Response::new()
            .status_code(status)
            .header(http::header::LOCATION.as_str(), url.as_ref())
    }

    fn set_default_content_type(&mut self, value: &'static str) {
        if !self.headers.contains_key(http::header::CONTENT_TYPE) {
            self.headers
                .insert(http::header::CONTENT_TYPE, HeaderValue::from_static(value));
        }
    }

    fn fail(mut self, err: Error) -> Self {
        self.deferred_error = Some(err);
        self
    }

    /// Surface a deferred build error (bad header, JSON serialization
    /// failure) as a real `Err`. Used by the Context builders.
    pub(crate) fn resolve(self) -> crate::error::Result<Response> {
        match self.deferred_error {
            Some(e) => Err(e),
            None => Ok(self),
        }
    }

    /// Resolve into wire parts, turning any deferred error into the
    /// standard error response.
    pub(crate) fn into_parts(self) -> (StatusCode, HeaderMap, Bytes) {
        if let Some(err) = self.deferred_error {
            return err.into_response_parts();
        }
        (self.status, self.headers, self.body)
    }
}

impl Default for Response {
    fn default() -> Self {
        Self::new()
    }
}

/// Builder returned by `Context::status(code)`. Its body methods
/// return `Result<Response, Error>` like the other Context builders,
/// so `c.status(201).json(user)` works as the last expression of a
/// handler that also used `?` earlier.
#[derive(Debug)]
pub struct StatusBuilder {
    base: Response,
}

impl StatusBuilder {
    pub(crate) fn new(base: Response) -> Self {
        Self { base }
    }

    /// Add a header before setting the body.
    pub fn header(self, name: impl AsRef<str>, value: impl AsRef<str>) -> Self {
        Self {
            base: self.base.header(name, value),
        }
    }

    /// Add a cookie before setting the body.
    pub fn cookie(self, cookie: crate::cookie::Cookie) -> Self {
        Self {
            base: self.base.cookie(cookie),
        }
    }

    /// Set a text body with the preset status.
    pub fn text(self, body: impl Into<String>) -> crate::error::Result<Response> {
        self.base.text(body).resolve()
    }

    /// Set an HTML body with the preset status.
    pub fn html(self, body: impl IntoHtml) -> crate::error::Result<Response> {
        self.base.html(body).resolve()
    }

    /// Serialize a JSON body with the preset status.
    pub fn json<T: serde::Serialize>(self, value: T) -> crate::error::Result<Response> {
        self.base.json(value).resolve()
    }
}

/// Chaining on the `Result<Response, Error>` that Context builders
/// return, so `c.text("hi").header("x-test", "yes")` stays a handler
/// return value while `?` keeps working earlier in the block.
///
/// In the prelude. Methods are no-ops on `Err`.
pub trait ResponseResultExt {
    /// Add or replace a header on the `Ok` response.
    fn header(self, name: impl AsRef<str>, value: impl AsRef<str>) -> Self;
    /// Append a `Set-Cookie` header on the `Ok` response.
    fn cookie(self, cookie: crate::cookie::Cookie) -> Self;
    /// Override the status code on the `Ok` response.
    fn status_code(self, status: StatusCode) -> Self;
    /// Override the status code from a `u16` on the `Ok` response.
    fn status_u16(self, code: u16) -> Self;
}

impl ResponseResultExt for crate::error::Result<Response> {
    fn header(self, name: impl AsRef<str>, value: impl AsRef<str>) -> Self {
        match self {
            Ok(r) => Ok(r.header(name, value).resolve()?),
            Err(e) => Err(e),
        }
    }

    fn cookie(self, cookie: crate::cookie::Cookie) -> Self {
        match self {
            Ok(r) => Ok(r.cookie(cookie).resolve()?),
            Err(e) => Err(e),
        }
    }

    fn status_code(self, status: StatusCode) -> Self {
        self.map(|r| r.status_code(status))
    }

    fn status_u16(self, code: u16) -> Self {
        match self {
            Ok(r) => Ok(r.status_u16(code).resolve()?),
            Err(e) => Err(e),
        }
    }
}

pub(crate) fn parse_header(
    name: &str,
    value: &str,
) -> Result<(http::HeaderName, HeaderValue), Error> {
    let name_parsed = http::HeaderName::try_from(name)
        .map_err(|e| Error::internal(format!("invalid header name '{name}': {e}")))?;
    let value_parsed = HeaderValue::try_from(value)
        .map_err(|e| Error::internal(format!("invalid header value for '{name}': {e}")))?;
    Ok((name_parsed, value_parsed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_builder_preserves_status() {
        let res = Response::new()
            .status_u16(201)
            .json(serde_json::json!({"a": 1}));
        let (status, headers, body) = res.into_parts();
        assert_eq!(status.as_u16(), 201);
        assert_eq!(headers[http::header::CONTENT_TYPE], "application/json");
        assert_eq!(body, r#"{"a":1}"#);
    }

    #[test]
    fn invalid_header_becomes_500() {
        let res = Response::new().text("x").header("bad name", "v");
        let (status, _, _) = res.into_parts();
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[test]
    fn redirect_sets_location() {
        let (status, headers, _) = Response::redirect("/login").into_parts();
        assert_eq!(status, StatusCode::FOUND);
        assert_eq!(headers[http::header::LOCATION], "/login");
    }
}
