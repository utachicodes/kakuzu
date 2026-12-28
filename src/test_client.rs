//! In-process test client, like Hono's `app.request(...)`.
//!
//! No port, no network: requests run through the same middleware
//! and handler pipeline as real HTTP.

use bytes::Bytes;
use http::{HeaderMap, Method, StatusCode, Version};

use crate::app::App;
use crate::context::RequestData;
use crate::error::Error;
use crate::response::ResponseBody;
use crate::server::{dispatch, error_parts};

/// A response from the test client.
pub struct TestResponse {
    status: StatusCode,
    headers: HeaderMap,
    body: Bytes,
}

impl TestResponse {
    pub fn status(&self) -> StatusCode {
        self.status
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|v| v.to_str().ok())
    }

    pub fn headers(&self) -> &HeaderMap {
        &self.headers
    }

    pub fn bytes(&self) -> &[u8] {
        &self.body
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    pub fn json<T: serde::de::DeserializeOwned>(
        &self,
    ) -> std::result::Result<T, serde_json::Error> {
        serde_json::from_slice(&self.body)
    }
}

/// Builder for a test request.
pub struct TestRequestBuilder<'a> {
    app: &'a App,
    method: Method,
    path: String,
    headers: HeaderMap,
    body: Bytes,
}

impl<'a> TestRequestBuilder<'a> {
    pub fn header(mut self, name: &str, value: &str) -> Self {
        let parsed_name = http::HeaderName::try_from(name).expect("invalid header name in test");
        let parsed_value =
            http::HeaderValue::try_from(value).expect("invalid header value in test");
        self.headers.insert(parsed_name, parsed_value);
        self
    }

    pub fn body(mut self, body: impl Into<Bytes>) -> Self {
        self.body = body.into();
        self
    }

    /// Attach a JSON body with the matching Content-Type.
    pub fn json<T: serde::Serialize>(mut self, value: &T) -> Self {
        self.body = Bytes::from(serde_json::to_vec(value).expect("test JSON serialization failed"));
        self.headers.insert(
            http::header::CONTENT_TYPE,
            http::HeaderValue::from_static("application/json"),
        );
        self
    }

    /// Send the request through the app in-process.
    pub async fn send(self) -> TestResponse {
        let built = self
            .app
            .built_arc()
            .unwrap_or_else(|e| panic!("invalid routes: {}", e.message()));

        let (path, query_string) = match self.path.split_once('?') {
            Some((p, q)) => (p.to_string(), q.to_string()),
            None => (self.path.clone(), String::new()),
        };

        if self.body.len() > built.body_limit {
            let err = Error::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                format!("request body exceeds limit of {} bytes", built.body_limit),
            );
            let (status, headers, body) = error_parts(err);
            return TestResponse {
                status,
                headers,
                body: match body {
                    ResponseBody::Bytes(b) => b,
                    ResponseBody::File(_) => Bytes::new(),
                    #[cfg(feature = "sse")]
                    ResponseBody::Stream(_) => Bytes::new(),
                },
            };
        }

        let data = RequestData {
            method: self.method,
            path,
            version: Version::HTTP_11,
            headers: self.headers,
            query_string,
            body: self.body,
            upgrade: None,
        };

        let (status, headers, body) = match dispatch(&built, data).await {
            Ok(res) => res.into_parts(),
            Err(e) => error_parts(e),
        };
        let body = match body {
            ResponseBody::Bytes(b) => b,
            ResponseBody::File(file) => {
                use http_body_util::BodyExt;
                match file.collect().await {
                    Ok(c) => c.to_bytes(),
                    Err(never) => match never {},
                }
            }
            #[cfg(feature = "sse")]
            ResponseBody::Stream(rx) => {
                use futures_util::StreamExt;
                let mut stream = Box::pin(rx);
                let mut out: Vec<u8> = Vec::new();
                while let Some(item) = stream.next().await {
                    match item {
                        Ok(b) => out.extend_from_slice(&b),
                        Err(_) => break,
                    }
                }
                Bytes::from(out)
            }
        };
        TestResponse {
            status,
            headers,
            body,
        }
    }
}

impl App {
    /// Send a GET request to `path` (query string allowed) without a
    /// network round trip, Hono test-client style.
    ///
    /// ```rust
    /// use kakuzu::prelude::*;
    ///
    /// # async fn run() {
    /// let mut app = App::new();
    /// app.get("/users/:id", |c: Context| async move {
    ///     let id: u32 = c.param("id")?;
    ///     c.json(json!({ "id": id }))
    /// });
    /// let res = app.request("/users/42").await;
    /// assert_eq!(res.status().as_u16(), 200);
    /// assert_eq!(res.text(), r#"{"id":42}"#);
    /// # }
    /// ```
    pub async fn request(&self, path: &str) -> TestResponse {
        self.request_builder("GET", path).send().await
    }

    /// Start building a request with a method and path:
    ///
    /// ```rust
    /// use kakuzu::prelude::*;
    ///
    /// # async fn run() {
    /// let mut app = App::new();
    /// app.post("/users", |c: Context| async move { c.status(201).text("made") });
    /// let res = app
    ///     .request_builder("POST", "/users")
    ///     .json(&json!({ "name": "ada" }))
    ///     .send()
    ///     .await;
    /// assert_eq!(res.status().as_u16(), 201);
    /// # }
    /// ```
    pub fn request_builder(&self, method: &str, path: &str) -> TestRequestBuilder<'_> {
        let method = Method::from_bytes(method.as_bytes())
            .unwrap_or_else(|_| panic!("invalid HTTP method '{method}' in test request"));
        TestRequestBuilder {
            app: self,
            method,
            path: path.to_string(),
            headers: HeaderMap::new(),
            body: Bytes::new(),
        }
    }
}
