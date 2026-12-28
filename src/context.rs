use std::any::Any;
use std::str::FromStr;
use std::sync::Arc;

use bytes::Bytes;
use http::{HeaderMap, Method, StatusCode, Version};

use crate::error::{Error, Result};
use crate::response::{Response, StatusBuilder, parse_header};

/// The single request object passed to every handler and middleware.
///
/// One `Context`, not ten extractor types. Handlers take it by value:
///
/// ```rust
/// use kakuzu::prelude::*;
///
/// # let _ = |c: Context| async move {
/// #     let id: u32 = c.param("id")?;
/// #     c.json(json!({ "id": id }))
/// # };
/// ```
pub struct Context {
    method: Method,
    path: String,
    version: Version,
    headers: HeaderMap,
    params: Vec<(String, String)>,
    query_params: Vec<(String, String)>,
    form_fields: Vec<(String, String)>,
    cookies: Vec<(String, String)>,
    body: Bytes,
    res_headers: HeaderMap,
    state: Option<Arc<dyn Any + Send + Sync>>,
    route_pattern: String,
    #[allow(dead_code)] // read only by the ws feature
    pub(crate) upgrade: std::sync::Mutex<Option<hyper::upgrade::OnUpgrade>>,
    #[allow(dead_code)] // read only by the ws feature
    pub(crate) body_limit: usize,
}

/// Wire-level request data before routing fills in params and state.
pub(crate) struct RequestData {
    pub method: Method,
    pub path: String,
    pub version: Version,
    pub headers: HeaderMap,
    pub query_string: String,
    pub body: Bytes,
    pub upgrade: Option<hyper::upgrade::OnUpgrade>,
}

impl Context {
    pub(crate) fn new(
        data: RequestData,
        params: Vec<(String, String)>,
        state: Option<Arc<dyn Any + Send + Sync>>,
        route_pattern: String,
        body_limit: usize,
    ) -> Self {
        let RequestData {
            method,
            path,
            version,
            headers,
            query_string,
            body,
            upgrade,
        } = data;
        let query_params = parse_pairs(&query_string, true);
        let is_form = headers
            .get(http::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|ct| ct.contains("application/x-www-form-urlencoded"));
        let form_fields = if is_form {
            parse_pairs(std::str::from_utf8(&body).unwrap_or(""), true)
        } else {
            Vec::new()
        };
        let cookies = headers
            .get(http::header::COOKIE)
            .and_then(|v| v.to_str().ok())
            .map(crate::cookie::parse_cookie_header)
            .unwrap_or_default();
        Self {
            method,
            path,
            version,
            headers,
            params,
            query_params,
            form_fields,
            cookies,
            body,
            res_headers: HeaderMap::new(),
            state,
            route_pattern,
            upgrade: std::sync::Mutex::new(upgrade),
            body_limit,
        }
    }

    /// The HTTP method of this request.
    pub fn method(&self) -> &Method {
        &self.method
    }

    /// The request path, without the query string.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The HTTP version of this request.
    pub fn version(&self) -> Version {
        self.version
    }

    /// Request headers.
    pub fn headers(&self) -> &HeaderMap {
        &self.headers
    }

    /// A request header value as a string, if present and valid UTF-8.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|v| v.to_str().ok())
    }

    /// The matched route pattern, for example `/users/:id`.
    pub fn route_pattern(&self) -> &str {
        &self.route_pattern
    }

    /// All path params as owned pairs.
    pub fn params(&self) -> &[(String, String)] {
        &self.params
    }

    /// Raw path param value by name.
    ///
    /// Parse failure is impossible here: this only fails when the route
    /// never defined a param with this name, which is a 500 because it
    /// is a programming error.
    pub fn param_str(&self, name: &str) -> Result<&str> {
        self.params
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
            .ok_or_else(|| {
                Error::internal(format!(
                    "route '{}' has no param '{name}' (params: {})",
                    self.route_pattern,
                    self.params
                        .iter()
                        .map(|(k, _)| k.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            })
    }

    /// Parse a path param as `T: FromStr`.
    ///
    /// ```rust
    /// use kakuzu::prelude::*;
    ///
    /// # let _ = |c: Context| async move {
    /// #     let id: u32 = c.param("id")?;
    /// #     c.text(id.to_string())
    /// # };
    /// ```
    ///
    /// A value that does not parse is a 400 naming the param and value.
    pub fn param<T: FromStr>(&self, name: &str) -> Result<T>
    where
        T::Err: std::fmt::Display,
    {
        let raw = self.param_str(name)?;
        raw.parse::<T>().map_err(|e| {
            Error::bad_request(format!("invalid value '{raw}' for param '{name}': {e}"))
        })
    }

    /// All query pairs, decoded.
    pub fn query_params(&self) -> &[(String, String)] {
        &self.query_params
    }

    /// Raw query value by name. Missing is a 400 naming the parameter.
    pub fn query_str(&self, name: &str) -> Result<&str> {
        self.query_params
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
            .ok_or_else(|| Error::bad_request(format!("missing query parameter '{name}'")))
    }

    /// Parse a query value as `T: FromStr`. Missing or unparsable is a 400.
    pub fn query<T: FromStr>(&self, name: &str) -> Result<T>
    where
        T::Err: std::fmt::Display,
    {
        let raw = self.query_str(name)?;
        raw.parse::<T>().map_err(|e| {
            Error::bad_request(format!(
                "invalid value '{raw}' for query parameter '{name}': {e}"
            ))
        })
    }

    /// A request cookie value by name, if the client sent one.
    pub fn cookie(&self, name: &str) -> Option<&str> {
        self.cookies
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// All request cookies as name/value pairs.
    pub fn cookies(&self) -> &[(String, String)] {
        &self.cookies
    }

    /// Set a response header. Requires `mut c`. Chaining `.header(...)`
    /// on the response usually reads better.
    pub fn set_header(&mut self, name: &str, value: &str) -> Result<()> {
        let (n, v) = parse_header(name, value)?;
        self.res_headers.insert(n, v);
        Ok(())
    }

    /// The buffered request body bytes.
    pub fn body_bytes(&self) -> &[u8] {
        &self.body
    }

    /// The request body as text. Invalid UTF-8 is a 400.
    pub async fn body_text(&self) -> Result<String> {
        std::str::from_utf8(&self.body)
            .map(|s| s.to_string())
            .map_err(|_| Error::bad_request("request body is not valid UTF-8"))
    }

    /// Deserialize the request body as JSON. Parse failure is a 400.
    pub async fn body_json<T: serde::de::DeserializeOwned>(&self) -> Result<T> {
        serde_json::from_slice(&self.body).map_err(Error::from)
    }

    /// Parsed form fields (only populated for
    /// `application/x-www-form-urlencoded` bodies). Field order is
    /// preserved and repeated keys are kept.
    pub fn body_form(&self) -> &[(String, String)] {
        &self.form_fields
    }

    /// Form fields as a map, last value wins for repeated keys.
    pub fn form_map(&self) -> std::collections::HashMap<String, String> {
        self.form_fields.iter().cloned().collect()
    }

    /// One form field by name. Missing is a 400 naming the field.
    pub fn form_str(&self, name: &str) -> Result<&str> {
        self.form_fields
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
            .ok_or_else(|| Error::bad_request(format!("missing form field '{name}'")))
    }

    /// The shared application state as `Arc<T>`.
    ///
    /// Set it once with [`App::with_state`](crate::App::with_state).
    /// Missing or wrong-typed state is a 500 with a message naming the
    /// expected type, because it is a programming error.
    ///
    /// Returning an `Arc` (not a reference) means the value outlives
    /// the context, which middleware passing `c` to `next.run(c)` needs.
    pub fn state<T: Any + Send + Sync + 'static>(&self) -> Result<Arc<T>> {
        let Some(state) = &self.state else {
            return Err(Error::internal(format!(
                "no state set on App (expected state of type {}); call App::with_state(...) in main",
                std::any::type_name::<T>()
            )));
        };
        state
            .downcast_ref::<Arc<T>>()
            .cloned()
            .ok_or_else(|| {
                Error::internal(format!(
                    "state type mismatch: expected {}, got a different type; check App::with_state(...)",
                    std::any::type_name::<T>()
                ))
            })
    }

    pub(crate) fn base_response(&self) -> Response {
        Response::with_headers(self.res_headers.clone())
    }

    /// A plain text response.
    ///
    /// Builders return `Result<Response, Error>` on purpose: when a
    /// handler uses `?` earlier in its async block, Rust infers the
    /// block return type from the last expression, and `?` only works
    /// when that type is a `Result`.
    pub fn text(&self, body: impl Into<String>) -> Result<Response> {
        self.base_response().text(body).resolve()
    }

    /// A JSON response. Serialization failure is a 500 `Err`.
    pub fn json<T: serde::Serialize>(&self, value: T) -> Result<Response> {
        self.base_response().json(value).resolve()
    }

    /// An HTML response from a string or a rendered component.
    pub fn html(&self, body: impl crate::element::IntoHtml) -> Result<Response> {
        self.base_response().html(body).resolve()
    }

    /// An HTML response from a `'static` string literal, with no
    /// copy of the body.
    pub fn html_static(&self, body: &'static str) -> Result<Response> {
        self.base_response().html_static(body).resolve()
    }

    /// A response with a raw byte body and an explicit Content-Type.
    /// Useful for serving the default stylesheet or built assets.
    pub fn bytes(&self, body: impl Into<Bytes>, content_type: &str) -> Result<Response> {
        self.base_response()
            .content_type(content_type)
            .body_bytes(body)
            .resolve()
    }

    /// Start a response with an explicit status, then chain
    /// `.json(...)`, `.text(...)`, or `.html(...)`.
    ///
    /// ```rust
    /// use kakuzu::prelude::*;
    ///
    /// # let _ = |c: Context| async move {
    /// #     c.status(201).json(json!({ "ok": true }))
    /// # };
    /// ```
    pub fn status(&self, code: u16) -> StatusBuilder {
        StatusBuilder::new(self.base_response().status_u16(code))
    }

    /// A redirect response. Defaults to 302.
    pub fn redirect(&self, url: impl AsRef<str>) -> Result<Response> {
        let res = self.base_response().status_code(StatusCode::FOUND);
        res.header(http::header::LOCATION.as_str(), url.as_ref())
            .resolve()
    }

    /// Raw request pieces for experts: method, path, version, headers.
    pub fn request_parts(&self) -> (&Method, &str, Version, &HeaderMap) {
        (&self.method, &self.path, self.version, &self.headers)
    }
}

/// Split `a=1&b=2` into decoded pairs. `+` becomes a space only when
/// `plus_as_space` is set (query strings and form bodies, per convention).
pub(crate) fn parse_pairs(input: &str, plus_as_space: bool) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for pair in input.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = match pair.split_once('=') {
            Some((k, v)) => (k, v),
            None => (pair, ""),
        };
        out.push((
            decode_component(k, plus_as_space),
            decode_component(v, plus_as_space),
        ));
    }
    out
}

/// Percent-decode one component. Invalid sequences pass through as-is.
pub(crate) fn decode_component(input: &str, plus_as_space: bool) -> String {
    let bytes = input.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..=i + 2]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(b) => {
                        out.push(b);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            b'+' if plus_as_space => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(params: Vec<(String, String)>, query: &str, body: Bytes) -> Context {
        Context::new(
            RequestData {
                method: Method::GET,
                path: "/users/1".to_string(),
                version: Version::HTTP_11,
                headers: HeaderMap::new(),
                query_string: query.to_string(),
                body,
                upgrade: None,
            },
            params,
            None,
            "/users/:id".to_string(),
            1024 * 1024,
        )
    }

    #[test]
    fn param_parse_ok_and_bad() {
        let c = ctx(vec![("id".into(), "42".into())], "", Bytes::new());
        assert_eq!(c.param::<u32>("id").unwrap(), 42);
        let c = ctx(vec![("id".into(), "abc".into())], "", Bytes::new());
        let err = c.param::<u32>("id").unwrap_err();
        assert_eq!(err.status(), StatusCode::BAD_REQUEST);
        assert!(err.message().contains("id"));
        assert!(err.message().contains("abc"));
    }

    #[test]
    fn missing_param_is_500_naming_route() {
        let c = ctx(vec![], "", Bytes::new());
        let err = c.param::<u32>("slug").unwrap_err();
        assert_eq!(err.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert!(err.message().contains("/users/:id"));
        assert!(err.message().contains("slug"));
    }

    #[test]
    fn query_parse_and_decode() {
        let c = ctx(vec![], "page=2&q=hello+world%21", Bytes::new());
        assert_eq!(c.query::<u32>("page").unwrap(), 2);
        assert_eq!(c.query_str("q").unwrap(), "hello world!");
        assert!(c.query::<u32>("missing").is_err());
    }

    #[test]
    fn state_missing_is_clear_500() {
        let c = ctx(vec![], "", Bytes::new());
        let err = c.state::<String>().unwrap_err();
        assert!(err.message().contains("with_state"));
    }
}
