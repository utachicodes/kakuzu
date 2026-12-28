use std::fmt;

/// The one error type for the whole framework.
///
/// Handlers return `Result<Response, Error>`. Use `?` on anything that
/// converts into `Error` and the framework turns the error into a JSON
/// response: `{"error": "message"}`.
///
/// # Examples
///
/// ```rust
/// use kakuzu::Error;
///
/// let err = Error::bad_request("name is required");
/// assert_eq!(err.status().as_u16(), 400);
/// ```
#[derive(Debug)]
pub struct Error {
    status: http::StatusCode,
    message: String,
    source: Option<Box<dyn std::error::Error + Send + Sync>>,
}

/// `Result<T, Error>` for Kakuzu handlers.
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// Create an error with an explicit status and message.
    pub fn new(status: http::StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
            source: None,
        }
    }

    /// Create an error keeping the original error as the source.
    pub fn with_source(
        status: http::StatusCode,
        message: impl Into<String>,
        source: impl std::error::Error + Send + Sync + 'static,
    ) -> Self {
        Self {
            status,
            message: message.into(),
            source: Some(Box::new(source)),
        }
    }

    /// 400 Bad Request.
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(http::StatusCode::BAD_REQUEST, message)
    }

    /// 401 Unauthorized.
    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self::new(http::StatusCode::UNAUTHORIZED, message)
    }

    /// 403 Forbidden.
    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(http::StatusCode::FORBIDDEN, message)
    }

    /// 404 Not Found.
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(http::StatusCode::NOT_FOUND, message)
    }

    /// 500 Internal Server Error.
    ///
    /// The message is for server logs. Clients only see
    /// `{"error": "internal server error"}`. The [`logger`](crate::logger)
    /// middleware prints the message and the `source` chain of 5xx errors
    /// to stderr; without it, the detail is not logged anywhere.
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(http::StatusCode::INTERNAL_SERVER_ERROR, message)
    }

    /// The HTTP status this error maps to.
    pub fn status(&self) -> http::StatusCode {
        self.status
    }

    /// The stored message. For 5xx errors this is the internal detail,
    /// not what the client receives.
    pub fn message(&self) -> &str {
        &self.message
    }

    pub(crate) fn into_response_parts(self) -> (http::StatusCode, http::HeaderMap, bytes::Bytes) {
        let mut headers = http::HeaderMap::new();
        headers.insert(
            http::header::CONTENT_TYPE,
            http::HeaderValue::from_static("application/json"),
        );
        let shown = if self.status.is_server_error() {
            "internal server error".to_string()
        } else {
            self.message.clone()
        };
        let body = serde_json::json!({ "error": shown }).to_string();
        (self.status, headers, bytes::Bytes::from(body))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.status, self.message)
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.source
            .as_deref()
            .map(|e| e as &(dyn std::error::Error + 'static))
    }
}

impl From<serde_json::Error> for Error {
    fn from(err: serde_json::Error) -> Self {
        Self::with_source(http::StatusCode::BAD_REQUEST, err.to_string(), err)
    }
}

impl From<std::io::Error> for Error {
    fn from(err: std::io::Error) -> Self {
        let msg = err.to_string();
        Self::with_source(http::StatusCode::INTERNAL_SERVER_ERROR, msg, err)
    }
}

impl From<http::Error> for Error {
    fn from(err: http::Error) -> Self {
        let msg = err.to_string();
        Self::with_source(http::StatusCode::INTERNAL_SERVER_ERROR, msg, err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_request_keeps_message() {
        let err = Error::bad_request("name is required");
        let (status, headers, body) = err.into_response_parts();
        assert_eq!(status, http::StatusCode::BAD_REQUEST);
        assert_eq!(headers[http::header::CONTENT_TYPE], "application/json");
        assert_eq!(body, r#"{"error":"name is required"}"#);
    }

    #[test]
    fn internal_hides_detail() {
        let err = Error::internal("db password wrong for host x");
        let (_status, _headers, body) = err.into_response_parts();
        assert_eq!(body, r#"{"error":"internal server error"}"#);
        assert!(!String::from_utf8_lossy(&body).contains("password"));
    }

    #[test]
    fn serde_error_is_400() {
        let err: Error = serde_json::from_str::<serde_json::Value>("{oops")
            .unwrap_err()
            .into();
        assert_eq!(err.status(), http::StatusCode::BAD_REQUEST);
    }
}
