use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use kakuzu::prelude::*;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

#[derive(Debug, Deserialize)]
struct NewUser {
    name: String,
}

#[derive(Debug, Serialize)]
struct CreatedUser {
    id: u32,
    name: String,
}

struct Counter(Arc<AtomicUsize>);

async fn spawn(app: App) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = app.serve(listener).await;
    });
    format!("127.0.0.1:{}", addr.port())
}

struct RawResponse {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl RawResponse {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

async fn request(addr: &str, method: &str, path: &str, body: Option<&str>) -> RawResponse {
    request_with_headers(addr, method, path, body, &[]).await
}

async fn request_with_headers(
    addr: &str,
    method: &str,
    path: &str,
    body: Option<&str>,
    headers: &[(&str, &str)],
) -> RawResponse {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let body = body.unwrap_or("");
    let mut extra = String::new();
    for (k, v) in headers {
        extra.push_str(&format!("{k}: {v}\r\n"));
    }
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nContent-Length: {}\r\n{extra}\r\n{body}",
        body.len()
    );
    stream.write_all(req.as_bytes()).await.unwrap();
    let mut buf = Vec::new();
    let read = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        stream.read_to_end(&mut buf),
    );
    read.await.unwrap().unwrap();
    let text = String::from_utf8_lossy(&buf).into_owned();
    let (head, body) = match text.split_once("\r\n\r\n") {
        Some((h, b)) => (h.to_string(), b.to_string()),
        None => (text.clone(), String::new()),
    };
    let mut lines = head.lines();
    let status_line = lines.next().unwrap_or("");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let headers = lines
        .filter_map(|l| {
            l.split_once(':')
                .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        })
        .collect();
    RawResponse {
        status,
        headers,
        body,
    }
}

#[tokio::test]
async fn hello_text() {
    let mut app = App::new();
    app.get("/", |c: Context| async move { c.text("Hello!") });
    let addr = spawn(app).await;
    let res = request(&addr, "GET", "/", None).await;
    assert_eq!(res.status, 200);
    assert_eq!(res.body, "Hello!");
    assert!(
        res.header("content-type").unwrap().contains("text/plain"),
        "headers: {:?}",
        res.headers
    );
}

#[tokio::test]
async fn param_typed_and_parse_error() {
    let mut app = App::new();
    app.get("/users/:id", |c: Context| async move {
        let id: u32 = c.param("id")?;
        c.json(json!({ "id": id }))
    });
    let addr = spawn(app).await;

    let ok = request(&addr, "GET", "/users/42", None).await;
    assert_eq!(ok.status, 200);
    assert_eq!(ok.body, r#"{"id":42}"#);

    let bad = request(&addr, "GET", "/users/abc", None).await;
    assert_eq!(bad.status, 400);
    assert!(bad.body.contains("\"error\""), "body: {}", bad.body);
    assert!(bad.body.contains("id"), "body: {}", bad.body);
    assert!(bad.body.contains("abc"), "body: {}", bad.body);
}

#[tokio::test]
async fn query_typed_and_missing() {
    let mut app = App::new();
    app.get("/search", |c: Context| async move {
        let page: u32 = c.query("page")?;
        let q = c.query_str("q")?.to_string();
        c.json(json!({ "page": page, "q": q }))
    });
    let addr = spawn(app).await;

    let ok = request(&addr, "GET", "/search?page=2&q=hello+world", None).await;
    assert_eq!(ok.status, 200);
    assert_eq!(ok.body, r#"{"page":2,"q":"hello world"}"#);

    let missing = request(&addr, "GET", "/search?q=x", None).await;
    assert_eq!(missing.status, 400);
    assert!(missing.body.contains("page"), "body: {}", missing.body);
}

#[tokio::test]
async fn json_body_and_status_builder() {
    let mut app = App::new();
    app.post("/users", |c: Context| async move {
        let user: NewUser = c.body_json().await?;
        c.status(201).json(CreatedUser {
            id: 1,
            name: user.name,
        })
    });
    let addr = spawn(app).await;

    let ok = request_with_headers(
        &addr,
        "POST",
        "/users",
        Some(r#"{"name":"ada"}"#),
        &[("Content-Type", "application/json")],
    )
    .await;
    assert_eq!(ok.status, 201);
    assert_eq!(ok.body, r#"{"id":1,"name":"ada"}"#);

    let bad = request(&addr, "POST", "/users", Some("{oops")).await;
    assert_eq!(bad.status, 400);
}

#[tokio::test]
async fn not_found_and_method_not_allowed() {
    let mut app = App::new();
    app.get("/users/:id", |c: Context| async move { c.text("one") });
    let addr = spawn(app).await;

    let nf = request(&addr, "GET", "/nope", None).await;
    assert_eq!(nf.status, 404);
    assert!(nf.body.contains("nope"), "body: {}", nf.body);

    let mna = request(&addr, "POST", "/users/1", Some("")).await;
    assert_eq!(mna.status, 405);
}

#[tokio::test]
async fn redirect_and_response_header() {
    let mut app = App::new();
    app.get("/old", |c: Context| async move { c.redirect("/users/1") });
    app.get("/hdr", |mut c: Context| async move {
        c.set_header("x-test", "yes")?;
        c.text("hi")
    });
    app.get("/hdr2", |c: Context| async move {
        c.text("hi").header("x-chain", "1")
    });
    let addr = spawn(app).await;

    let res = request(&addr, "GET", "/old", None).await;
    assert_eq!(res.status, 302);
    assert_eq!(res.header("location"), Some("/users/1"));

    let res = request(&addr, "GET", "/hdr", None).await;
    assert_eq!(res.status, 200);
    assert_eq!(res.header("x-test"), Some("yes"));

    let res = request(&addr, "GET", "/hdr2", None).await;
    assert_eq!(res.status, 200);
    assert_eq!(res.header("x-chain"), Some("1"));
}

#[tokio::test]
async fn wildcard_and_native_brace_pattern() {
    let mut app = App::new();
    app.get("/files/*path", |c: Context| async move {
        let path = c.param_str("path")?.to_string();
        c.text(path)
    });
    app.get("/native/{id}", |c: Context| async move {
        let id = c.param_str("id")?.to_string();
        c.text(id)
    });
    let addr = spawn(app).await;

    let res = request(&addr, "GET", "/files/a/b/c.txt", None).await;
    assert_eq!(res.status, 200);
    assert_eq!(res.body, "a/b/c.txt");

    let res = request(&addr, "GET", "/native/xyz", None).await;
    assert_eq!(res.body, "xyz");
}

#[tokio::test]
async fn mounted_router_and_trailing_slash() {
    let mut app = App::new();
    let api = Router::new().get("/health", |c: Context| async move { c.text("ok") });
    app.route("/api", api);
    app.get("/users/:id", |c: Context| async move { c.text("one") });
    let addr = spawn(app).await;

    let res = request(&addr, "GET", "/api/health", None).await;
    assert_eq!(res.status, 200);
    assert_eq!(res.body, "ok");

    // Trailing slash is a different route (documented behavior).
    let res = request(&addr, "GET", "/users/1/", None).await;
    assert_eq!(res.status, 404);
}

#[tokio::test]
async fn head_answers_like_get_without_body() {
    let mut app = App::new();
    app.get("/", |c: Context| async move { c.text("Hello!") });
    let addr = spawn(app).await;

    let res = request(&addr, "HEAD", "/", None).await;
    assert_eq!(res.status, 200);
    assert_eq!(res.body, "");
    assert_eq!(res.header("content-length"), Some("6"));
}

#[tokio::test]
async fn shared_state_counter() {
    let mut app = App::new().with_state(Counter(Arc::new(AtomicUsize::new(0))));
    app.post("/inc", |c: Context| async move {
        let state = c.state::<Counter>()?;
        let n = state.0.fetch_add(1, Ordering::SeqCst) + 1;
        c.text(n.to_string())
    });
    let addr = spawn(app).await;

    assert_eq!(request(&addr, "POST", "/inc", Some("")).await.body, "1");
    assert_eq!(request(&addr, "POST", "/inc", Some("")).await.body, "2");
}

#[tokio::test]
async fn body_limit_is_413() {
    let mut app = App::new().body_limit(4);
    app.post("/echo", |c: Context| async move { c.text("ok") });
    let addr = spawn(app).await;

    let res = request(&addr, "POST", "/echo", Some("12345")).await;
    assert_eq!(res.status, 413);
}

#[tokio::test]
async fn last_registration_wins_for_duplicate_route() {
    let mut app = App::new();
    app.get("/dup", |c: Context| async move { c.text("first") });
    app.get("/dup", |c: Context| async move { c.text("second") });
    let addr = spawn(app).await;

    let res = request(&addr, "GET", "/dup", None).await;
    assert_eq!(res.body, "second");
}
