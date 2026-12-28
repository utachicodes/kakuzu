//! Auth primitives: session cookie helpers, CSRF verification, and small
//! middleware/context shapes.
//!
//! These are low-level building blocks, not a full auth provider. The app
//! owns user storage, password hashing, session storage, and token
//! generation. Kakuzu provides safe cookie shaping and request checks.

use std::future::Future;
use std::pin::Pin;

use crate::context::Context;
use crate::cookie::{Cookie, SameSite};
use crate::error::{Error, Result};
use crate::handler::Middleware;
use crate::next::Next;
use crate::response::Response;

/// Safe defaults for a session-id cookie.
///
/// This helper only shapes and reads a session cookie. It does not create
/// session IDs, store sessions, or authenticate users. The application
/// generates a cryptographically random session ID and stores the session
/// server-side.
///
/// Defaults: `Path=/`, `HttpOnly`, `SameSite=Lax`, no `Domain`, no
/// `Max-Age` (browser session cookie), and `Secure` off so local HTTP
/// development works. Set [`SessionCookie::secure`] to `true` in
/// production.
#[derive(Debug, Clone)]
pub struct SessionCookie {
    name: String,
    path: String,
    domain: Option<String>,
    max_age_secs: Option<i64>,
    http_only: bool,
    secure: bool,
    same_site: SameSite,
}

impl SessionCookie {
    /// Create a session cookie config with safe defaults.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            path: "/".to_string(),
            domain: None,
            max_age_secs: None,
            http_only: true,
            secure: false,
            same_site: SameSite::Lax,
        }
    }

    /// Cookie name.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn path(mut self, path: impl Into<String>) -> Self {
        self.path = path.into();
        self
    }

    pub fn domain(mut self, domain: impl Into<String>) -> Self {
        self.domain = Some(domain.into());
        self
    }

    /// Set `Max-Age`. Omit for a browser-session cookie.
    pub fn max_age_secs(mut self, secs: i64) -> Self {
        self.max_age_secs = Some(secs);
        self
    }

    pub fn http_only(mut self, on: bool) -> Self {
        self.http_only = on;
        self
    }

    /// Mark the cookie `Secure`. Enable this in production.
    pub fn secure(mut self, on: bool) -> Self {
        self.secure = on;
        self
    }

    pub fn same_site(mut self, same_site: SameSite) -> Self {
        self.same_site = same_site;
        self
    }

    /// Build a `Set-Cookie` value for an existing session ID.
    ///
    /// The value is the session ID supplied by the application. This
    /// function does not validate that the ID is random or unguessable;
    /// the application must generate it with a cryptographically secure
    /// source.
    pub fn make(&self, session_id: impl Into<String>) -> Cookie {
        let mut cookie = Cookie::new(self.name.clone(), session_id)
            .path(self.path.clone())
            .http_only(self.http_only)
            .secure(self.secure)
            .same_site(self.same_site);
        if let Some(domain) = &self.domain {
            cookie = cookie.domain(domain.clone());
        }
        if let Some(max_age) = self.max_age_secs {
            cookie = cookie.max_age_secs(max_age);
        }
        cookie
    }

    /// Build a cookie that clears this session cookie in the browser.
    pub fn clear(&self) -> Cookie {
        let mut cookie = Cookie::delete(self.name.clone())
            .path(self.path.clone())
            .http_only(self.http_only)
            .secure(self.secure)
            .same_site(self.same_site);
        if let Some(domain) = &self.domain {
            cookie = cookie.domain(domain.clone());
        }
        cookie
    }

    /// Read the session ID from request cookies.
    pub fn read<'a>(&self, c: &'a Context) -> Option<&'a str> {
        c.cookie(&self.name)
    }

    /// Read the session ID or return `401 Unauthorized`.
    pub fn require<'a>(&self, c: &'a Context) -> Result<&'a str> {
        self.read(c)
            .filter(|v| !v.is_empty())
            .ok_or_else(|| Error::unauthorized("missing session"))
    }
}

/// CSRF protection helpers for cookie-authenticated form posts.
///
/// This is a small double-submit check: the request must carry the same
/// token in a cookie and in either a form field or the `X-CSRF-Token`
/// header. The comparison is constant-time.
///
/// This helper does not generate tokens and does not store them. The
/// application must generate tokens with a cryptographically secure
/// random source and rotate them according to its session policy.
///
/// The cookie should be `SameSite=Lax` or `Strict` and `Secure` in
/// production. It is not `HttpOnly` by default because some apps read the
/// token from JavaScript; for plain HTML form posts, you can set
/// [`CsrfConfig::cookie_http_only`] to `true`.
#[derive(Debug, Clone)]
pub struct CsrfConfig {
    cookie_name: String,
    field_name: String,
    header_name: String,
    cookie_path: String,
    cookie_secure: bool,
    cookie_http_only: bool,
    cookie_same_site: SameSite,
}

impl CsrfConfig {
    /// Create a CSRF config with defaults.
    ///
    /// Defaults: cookie `kakuzu.csrf`, form field `csrf_token`, header
    /// `x-csrf-token`, `Path=/`, `Secure=false`, `HttpOnly=false`,
    /// `SameSite=Lax`.
    pub fn new() -> Self {
        Self {
            cookie_name: "kakuzu.csrf".to_string(),
            field_name: "csrf_token".to_string(),
            header_name: "x-csrf-token".to_string(),
            cookie_path: "/".to_string(),
            cookie_secure: false,
            cookie_http_only: false,
            cookie_same_site: SameSite::Lax,
        }
    }

    pub fn cookie_name(&self) -> &str {
        &self.cookie_name
    }

    pub fn field_name(&self) -> &str {
        &self.field_name
    }

    pub fn header_name(&self) -> &str {
        &self.header_name
    }

    pub fn cookie_name_mut(mut self, name: impl Into<String>) -> Self {
        self.cookie_name = name.into();
        self
    }

    pub fn field_name_mut(mut self, name: impl Into<String>) -> Self {
        self.field_name = name.into();
        self
    }

    pub fn header_name_mut(mut self, name: impl Into<String>) -> Self {
        self.header_name = name.into();
        self
    }

    pub fn cookie_path(mut self, path: impl Into<String>) -> Self {
        self.cookie_path = path.into();
        self
    }

    pub fn cookie_secure(mut self, on: bool) -> Self {
        self.cookie_secure = on;
        self
    }

    pub fn cookie_http_only(mut self, on: bool) -> Self {
        self.cookie_http_only = on;
        self
    }

    pub fn cookie_same_site(mut self, same_site: SameSite) -> Self {
        self.cookie_same_site = same_site;
        self
    }

    /// Build the CSRF cookie carrying `token`.
    pub fn token_cookie(&self, token: impl Into<String>) -> Cookie {
        Cookie::new(self.cookie_name.clone(), token)
            .path(self.cookie_path.clone())
            .http_only(self.cookie_http_only)
            .secure(self.cookie_secure)
            .same_site(self.cookie_same_site)
    }

    /// Build a cookie that clears the CSRF cookie.
    pub fn clear_cookie(&self) -> Cookie {
        Cookie::delete(self.cookie_name.clone())
            .path(self.cookie_path.clone())
            .http_only(self.cookie_http_only)
            .secure(self.cookie_secure)
            .same_site(self.cookie_same_site)
    }

    /// Read the CSRF token from the request cookie.
    pub fn cookie_token<'a>(&self, c: &'a Context) -> Option<&'a str> {
        c.cookie(&self.cookie_name)
    }

    /// Read the submitted CSRF token from the form field or header.
    pub fn submitted_token<'a>(&self, c: &'a Context) -> Option<&'a str> {
        c.body_form()
            .iter()
            .find(|(k, _)| k == &self.field_name)
            .map(|(_, v)| v.as_str())
            .or_else(|| c.header(&self.header_name))
    }

    /// Verify the double-submit CSRF token.
    ///
    /// Returns `403 Forbidden` when the cookie is missing, the submitted
    /// token is missing, or the values do not match.
    pub fn verify(&self, c: &Context) -> Result<()> {
        let cookie = self
            .cookie_token(c)
            .filter(|v| !v.is_empty())
            .ok_or_else(|| Error::forbidden("missing csrf cookie"))?;
        let submitted = self
            .submitted_token(c)
            .filter(|v| !v.is_empty())
            .ok_or_else(|| Error::forbidden("missing csrf token"))?;
        if constant_time_eq(cookie.as_bytes(), submitted.as_bytes()) {
            Ok(())
        } else {
            Err(Error::forbidden("invalid csrf token"))
        }
    }
}

impl Default for CsrfConfig {
    fn default() -> Self {
        Self::new()
    }
}

/// Middleware that requires a non-empty session cookie.
///
/// This only checks that a session cookie is present. It does not load a
/// session record or attach a user. Applications that need a user object
/// should read the session ID with [`SessionCookie::require`] and perform
/// their own lookup.
pub fn require_session(session: SessionCookie) -> RequireSession {
    RequireSession { session }
}

/// See [`require_session`].
pub struct RequireSession {
    session: SessionCookie,
}

impl Middleware for RequireSession {
    fn call_middleware(
        &self,
        c: Context,
        next: Next,
    ) -> Pin<Box<dyn Future<Output = Result<Response>> + Send>> {
        let session = self.session.clone();
        Box::pin(async move {
            session.require(&c)?;
            next.run(c).await
        })
    }
}

/// Constant-time equality for secrets/tokens.
///
/// Returns `false` when lengths differ. The content comparison runs in
/// constant time for equal-length inputs.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{Context, RequestData};
    use bytes::Bytes;
    use http::{HeaderMap, Method, Version};

    fn ctx_with(headers: HeaderMap, body: Bytes, content_type: Option<&str>) -> Context {
        let mut headers = headers;
        if let Some(ct) = content_type {
            headers.insert(http::header::CONTENT_TYPE, ct.parse().unwrap());
        }
        Context::new(
            RequestData {
                method: Method::POST,
                path: "/submit".to_string(),
                version: Version::HTTP_11,
                headers,
                query_string: String::new(),
                body,
                upgrade: None,
            },
            vec![],
            None,
            "/submit".to_string(),
            1024 * 1024,
        )
    }

    #[test]
    fn session_cookie_defaults_and_read() {
        let session = SessionCookie::new("sid");
        let cookie = session.make("abc123");
        let rendered = cookie.to_string();
        assert!(rendered.contains("sid=abc123"), "{rendered}");
        assert!(rendered.contains("Path=/"), "{rendered}");
        assert!(rendered.contains("HttpOnly"), "{rendered}");
        assert!(rendered.contains("SameSite=Lax"), "{rendered}");
        assert!(!rendered.contains("Secure"), "{rendered}");

        let mut headers = HeaderMap::new();
        headers.insert(http::header::COOKIE, "sid=abc123".parse().unwrap());
        let c = ctx_with(headers, Bytes::new(), None);
        assert_eq!(session.read(&c), Some("abc123"));
        assert_eq!(session.require(&c).unwrap(), "abc123");
    }

    #[test]
    fn session_cookie_clear_and_secure() {
        let session = SessionCookie::new("sid")
            .secure(true)
            .same_site(SameSite::Strict)
            .domain("example.com")
            .max_age_secs(3600);
        let rendered = session.make("v").to_string();
        assert!(rendered.contains("Secure"), "{rendered}");
        assert!(rendered.contains("SameSite=Strict"), "{rendered}");
        assert!(rendered.contains("Domain=example.com"), "{rendered}");
        assert!(rendered.contains("Max-Age=3600"), "{rendered}");

        let cleared = session.clear().to_string();
        assert!(cleared.contains("sid="), "{cleared}");
        assert!(cleared.contains("Max-Age=0"), "{cleared}");
        assert!(cleared.contains("Secure"), "{cleared}");
    }

    #[test]
    fn session_require_missing_is_401() {
        let session = SessionCookie::new("sid");
        let c = ctx_with(HeaderMap::new(), Bytes::new(), None);
        let err = session.require(&c).unwrap_err();
        assert_eq!(err.status(), http::StatusCode::UNAUTHORIZED);
    }

    #[test]
    fn csrf_verifies_form_field() {
        let csrf = CsrfConfig::new();
        let mut headers = HeaderMap::new();
        headers.insert(http::header::COOKIE, "kakuzu.csrf=tok".parse().unwrap());
        let c = ctx_with(
            headers,
            Bytes::from("csrf_token=tok&name=ada"),
            Some("application/x-www-form-urlencoded"),
        );
        csrf.verify(&c).unwrap();
    }

    #[test]
    fn csrf_verifies_header() {
        let csrf = CsrfConfig::new();
        let mut headers = HeaderMap::new();
        headers.insert(http::header::COOKIE, "kakuzu.csrf=tok".parse().unwrap());
        headers.insert("x-csrf-token", "tok".parse().unwrap());
        let c = ctx_with(headers, Bytes::new(), None);
        csrf.verify(&c).unwrap();
    }

    #[test]
    fn csrf_rejects_missing_or_mismatch() {
        let csrf = CsrfConfig::new();
        let c = ctx_with(HeaderMap::new(), Bytes::new(), None);
        assert_eq!(
            csrf.verify(&c).unwrap_err().status(),
            http::StatusCode::FORBIDDEN
        );

        let mut headers = HeaderMap::new();
        headers.insert(http::header::COOKIE, "kakuzu.csrf=tok".parse().unwrap());
        let c = ctx_with(
            headers,
            Bytes::from("csrf_token=wrong"),
            Some("application/x-www-form-urlencoded"),
        );
        let err = csrf.verify(&c).unwrap_err();
        assert_eq!(err.status(), http::StatusCode::FORBIDDEN);
        assert!(err.message().contains("invalid"));
    }

    #[test]
    fn csrf_cookie_shape() {
        let csrf = CsrfConfig::new().cookie_secure(true).cookie_http_only(true);
        let rendered = csrf.token_cookie("t").to_string();
        assert!(rendered.contains("kakuzu.csrf=t"), "{rendered}");
        assert!(rendered.contains("Secure"), "{rendered}");
        assert!(rendered.contains("HttpOnly"), "{rendered}");
        assert!(rendered.contains("SameSite=Lax"), "{rendered}");
    }

    #[test]
    fn constant_time_eq_cases() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"ab"));
        assert!(constant_time_eq(b"", b""));
    }
}
