/// SameSite cookie attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SameSite {
    Lax,
    Strict,
    None,
}

impl SameSite {
    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            SameSite::Lax => "Lax",
            SameSite::Strict => "Strict",
            SameSite::None => "None",
        }
    }
}

use crate::Error;

/// RFC 7230 token character.
fn is_token_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'!' | b'#'
                | b'$'
                | b'%'
                | b'&'
                | b'\''
                | b'*'
                | b'+'
                | b'-'
                | b'.'
                | b'^'
                | b'_'
                | b'`'
                | b'|'
                | b'~'
        )
}

/// RFC 6265 cookie-octet: %x21 / %x23-2B / %x2D-3A / %x3C-5B / %x5D-7E.
fn is_cookie_octet(b: u8) -> bool {
    matches!(b, 0x21 | 0x23..=0x2b | 0x2d..=0x3a | 0x3c..=0x5b | 0x5d..=0x7e)
}

/// A cookie to set on a response.
///
/// ```rust
/// use kakuzu::prelude::*;
///
/// let cookie = Cookie::new("session", "abc")
///     .http_only(true)
///     .same_site(SameSite::Lax)
///     .max_age_secs(3600);
/// assert!(cookie.to_string().contains("session=abc"));
/// ```
#[derive(Debug, Clone)]
pub struct Cookie {
    name: String,
    value: String,
    path: Option<String>,
    domain: Option<String>,
    max_age_secs: Option<i64>,
    http_only: bool,
    secure: bool,
    same_site: Option<SameSite>,
}

impl Cookie {
    /// A cookie with just a name and value (Path defaults to `/` when set).
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            path: None,
            domain: None,
            max_age_secs: None,
            http_only: false,
            secure: false,
            same_site: None,
        }
    }

    /// A cookie that deletes the named cookie (empty value, expired).
    pub fn delete(name: impl Into<String>) -> Self {
        Self::new(name, "").path("/").max_age_secs(0)
    }

    pub fn path(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self
    }

    pub fn domain(mut self, domain: impl Into<String>) -> Self {
        self.domain = Some(domain.into());
        self
    }

    pub fn max_age_secs(mut self, secs: i64) -> Self {
        self.max_age_secs = Some(secs);
        self
    }

    pub fn http_only(mut self, on: bool) -> Self {
        self.http_only = on;
        self
    }

    pub fn secure(mut self, on: bool) -> Self {
        self.secure = on;
        self
    }

    pub fn same_site(mut self, same_site: SameSite) -> Self {
        self.same_site = Some(same_site);
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Check the cookie against the RFC 6265 grammar, so no part can
    /// smuggle extra attributes into the `Set-Cookie` line.
    ///
    /// - the name must be a non-empty RFC 7230 token;
    /// - the value must be cookie-octets (no whitespace, `"`, `,`, `;`,
    ///   `\\` or control characters), optionally wrapped in double quotes;
    /// - the path must not contain `;` or control characters;
    /// - the domain may only contain ASCII letters, digits, `.`, `-` and `_`;
    /// - `SameSite=None` requires `Secure` (browsers drop it otherwise).
    ///
    /// [`Response::cookie`](crate::Response::cookie) calls this and fails
    /// the response with an internal error when it returns `Err`.
    ///
    /// ```rust
    /// use kakuzu::prelude::*;
    ///
    /// assert!(Cookie::new("theme", "dark").validate().is_ok());
    /// assert!(Cookie::new("theme", "x; Domain=evil.example").validate().is_err());
    /// ```
    pub fn validate(&self) -> crate::Result<()> {
        let bad = |what: &str| Err(Error::internal(format!("invalid cookie: {what}")));
        if self.name.is_empty() || !self.name.bytes().all(is_token_byte) {
            return bad("name must be a non-empty token");
        }
        let value = self.value.as_str();
        let inner = value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .unwrap_or(value);
        if !inner.bytes().all(is_cookie_octet) {
            return bad("value contains characters not allowed in a cookie");
        }
        if let Some(path) = &self.path
            && !path.bytes().all(|b| b >= 0x20 && b != 0x7f && b != b';')
        {
            return bad("path contains ';' or control characters");
        }
        if let Some(domain) = &self.domain
            && !domain
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
        {
            return bad("domain contains disallowed characters");
        }
        if self.same_site == Some(SameSite::None) && !self.secure {
            return bad("SameSite=None requires Secure");
        }
        Ok(())
    }

    /// Render as a `Set-Cookie` header value.
    ///
    /// This does not validate: call [`validate`](Cookie::validate) first
    /// when rendering outside [`Response::cookie`](crate::Response::cookie).
    pub fn to_header_value(&self) -> String {
        let mut out = format!("{}={}", self.name, self.value);
        let path = self.path.as_deref().unwrap_or("/");
        out.push_str(&format!("; Path={path}"));
        if let Some(domain) = &self.domain {
            out.push_str(&format!("; Domain={domain}"));
        }
        if let Some(max_age) = self.max_age_secs {
            out.push_str(&format!("; Max-Age={max_age}"));
        }
        if self.http_only {
            out.push_str("; HttpOnly");
        }
        if self.secure {
            out.push_str("; Secure");
        }
        if let Some(ss) = &self.same_site {
            out.push_str(&format!("; SameSite={}", ss.as_str()));
        }
        out
    }
}

impl std::fmt::Display for Cookie {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_header_value())
    }
}

/// Parse a `Cookie` request header into name/value pairs.
/// Surrounding quotes on values are stripped. No percent-decoding:
/// cookie values are opaque.
pub(crate) fn parse_cookie_header(header: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for part in header.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((name, value)) = part.split_once('=') {
            let value = value.trim();
            let value = value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(value);
            out.push((name.trim().to_string(), value.to_string()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_attrs() {
        let c = Cookie::new("session", "abc")
            .http_only(true)
            .secure(true)
            .same_site(SameSite::Lax)
            .max_age_secs(60);
        let s = c.to_string();
        assert!(s.contains("session=abc"), "{s}");
        assert!(s.contains("Path=/"), "{s}");
        assert!(s.contains("Max-Age=60"), "{s}");
        assert!(s.contains("HttpOnly"), "{s}");
        assert!(s.contains("Secure"), "{s}");
        assert!(s.contains("SameSite=Lax"), "{s}");
    }

    fn invalid(c: Cookie) -> bool {
        c.validate().is_err()
    }

    #[test]
    fn rejects_attribute_injection_in_value() {
        assert!(invalid(Cookie::new("pref", "x; Domain=evil.example")));
        assert!(invalid(Cookie::new("pref", "a,b")));
        assert!(invalid(Cookie::new("pref", "a b")));
        assert!(invalid(Cookie::new("pref", "a\"b")));
        assert!(invalid(Cookie::new("pref", "a\\b")));
        assert!(invalid(Cookie::new("pref", "a\r\nSet-Cookie: x=y")));
    }

    #[test]
    fn rejects_bad_names() {
        for name in ["", "a b", "a;b", "a=b", "a,b", "a\"b", "na\tme", "naïve"] {
            assert!(invalid(Cookie::new(name, "v")), "{name:?}");
        }
    }

    #[test]
    fn rejects_bad_path_and_domain() {
        assert!(invalid(Cookie::new("a", "1").path("/; Secure")));
        assert!(invalid(Cookie::new("a", "1").path("/\n")));
        assert!(invalid(Cookie::new("a", "1").domain("a.com; Path=/x")));
        assert!(invalid(Cookie::new("a", "1").domain("a.com b")));
    }

    #[test]
    fn rejects_samesite_none_without_secure() {
        assert!(invalid(Cookie::new("a", "1").same_site(SameSite::None)));
    }

    #[test]
    fn accepts_valid_cookies() {
        assert!(Cookie::new("session", "abc.DEF-123_%7E").validate().is_ok());
        assert!(Cookie::new("q", "\"quoted\"").validate().is_ok());
        assert!(Cookie::new("empty", "").validate().is_ok());
        assert!(Cookie::delete("session").validate().is_ok());
        assert!(
            Cookie::new("a", "1")
                .path("/app")
                .domain(".example.com")
                .secure(true)
                .same_site(SameSite::None)
                .validate()
                .is_ok()
        );
    }

    #[test]
    fn parses_header() {
        let pairs = parse_cookie_header("a=1; b=\"two\"; c=hello world");
        assert_eq!(
            pairs,
            vec![
                ("a".to_string(), "1".to_string()),
                ("b".to_string(), "two".to_string()),
                ("c".to_string(), "hello world".to_string()),
            ]
        );
    }
}
