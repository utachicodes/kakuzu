//! User route patterns use the Hono/Express shapes `/users/:id` and
//! `/files/*path`. The `matchit` 0.9 router underneath uses
//! `/users/{id}` and `/files/{*path}`. This module translates between
//! the two, and also accepts the native `{id}` form unchanged.

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Translated {
    pub pattern: String,
    /// True when the user wrote a bare `*`. matchit stores that value
    /// under `rest`; dispatch also exposes it as `*`.
    pub bare_wildcard: bool,
}

fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Read an identifier starting at `start`. Returns (name, next_index).
fn read_ident(chars: &[char], start: usize) -> (String, usize) {
    let mut name = String::new();
    let mut i = start;
    if i < chars.len() && is_ident_start(chars[i]) {
        while i < chars.len() && is_ident(chars[i]) {
            name.push(chars[i]);
            i += 1;
        }
    }
    (name, i)
}

pub(crate) fn translate(pattern: &str) -> Result<Translated, String> {
    if pattern.is_empty() {
        return Err("route pattern must not be empty".to_string());
    }
    if !pattern.starts_with('/') {
        return Err(format!("route pattern '{pattern}' must start with '/'"));
    }
    if pattern.contains('{') {
        let opens = pattern.matches('{').count();
        let closes = pattern.matches('}').count();
        if opens != closes {
            return Err(format!("route pattern '{pattern}' has unbalanced braces"));
        }
        return Ok(Translated {
            pattern: pattern.to_string(),
            bare_wildcard: false,
        });
    }

    let chars: Vec<char> = pattern.chars().collect();
    let mut out = String::with_capacity(pattern.len() + 8);
    let mut bare_wildcard = false;
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        match ch {
            ':' => {
                let (name, next) = read_ident(&chars, i + 1);
                if name.is_empty() {
                    out.push(':');
                    i += 1;
                } else {
                    out.push('{');
                    out.push_str(&name);
                    out.push('}');
                    i = next;
                }
            }
            '*' => {
                let (name, next) = read_ident(&chars, i + 1);
                if next < chars.len() {
                    return Err(format!(
                        "route pattern '{pattern}': wildcard '*{name}' must be the last segment"
                    ));
                }
                if name.is_empty() {
                    bare_wildcard = true;
                    out.push_str("{*rest}");
                } else {
                    out.push('{');
                    out.push('*');
                    out.push_str(&name);
                    out.push('}');
                }
                i = next;
            }
            _ => {
                out.push(ch);
                i += 1;
            }
        }
    }
    Ok(Translated {
        pattern: out,
        bare_wildcard,
    })
}

/// Join a mount prefix with a route pattern.
/// `("/api", "/health")` -> `"/api/health"`, `("/api", "/")` -> `"/api/"`,
/// `("/", "/health")` -> `"/health"`.
pub(crate) fn join_prefix(prefix: &str, pattern: &str) -> String {
    if prefix == "/" || prefix.is_empty() {
        return pattern.to_string();
    }
    let prefix = prefix.trim_end_matches('/');
    if pattern == "/" {
        format!("{prefix}/")
    } else if let Some(rest) = pattern.strip_prefix('/') {
        format!("{prefix}/{rest}")
    } else {
        format!("{prefix}/{pattern}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_param_and_wildcard() {
        assert_eq!(translate("/users/:id").unwrap().pattern, "/users/{id}");
        assert_eq!(translate("/files/*path").unwrap().pattern, "/files/{*path}");
        let bare = translate("/files/*").unwrap();
        assert_eq!(bare.pattern, "/files/{*rest}");
        assert!(bare.bare_wildcard);
    }

    #[test]
    fn native_syntax_passes_through() {
        assert_eq!(translate("/users/{id}").unwrap().pattern, "/users/{id}");
    }

    #[test]
    fn wildcard_must_be_last() {
        assert!(translate("/files/*path/edit").is_err());
    }

    #[test]
    fn rejects_bad_patterns() {
        assert!(translate("").is_err());
        assert!(translate("users").is_err());
        assert!(translate("/users/{id").is_err());
    }

    #[test]
    fn join_prefix_cases() {
        assert_eq!(join_prefix("/api", "/health"), "/api/health");
        assert_eq!(join_prefix("/api", "/"), "/api/");
        assert_eq!(join_prefix("/", "/health"), "/health");
        assert_eq!(join_prefix("/api/", "/health"), "/api/health");
    }
}
