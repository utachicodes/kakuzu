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

    /// Render as a `Set-Cookie` header value.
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
