use std::sync::{Arc, Mutex};

use kakuzu::prelude::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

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

async fn request(
    addr: &str,
    method: &str,
    path: &str,
    body: &[u8],
    headers: &[(&str, &str)],
) -> RawResponse {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let mut extra = String::new();
    for (k, v) in headers {
        extra.push_str(&format!("{k}: {v}\r\n"));
    }
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nContent-Length: {}\r\n{extra}\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).await.unwrap();
    stream.write_all(body).await.unwrap();
    let mut buf = Vec::new();
    tokio::time::timeout(
        std::time::Duration::from_secs(5),
        stream.read_to_end(&mut buf),
    )
    .await
    .unwrap()
    .unwrap();
    let text = String::from_utf8_lossy(&buf).into_owned();
    let (head, body) = match text.split_once("\r\n\r\n") {
        Some((h, b)) => (h.to_string(), b.to_string()),
        None => (text.clone(), String::new()),
    };
    let mut lines = head.lines();
    let status: u16 = lines
        .next()
        .unwrap_or("")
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
async fn middleware_onion_order_and_modify_response() {
    let log = Arc::new(Mutex::new(Vec::<String>::new()));
    let log2 = log.clone();

    let mut app = App::new();
    app.middleware({
        let log = log.clone();
        move |c: Context, next: Next| {
            let log = log.clone();
            async move {
                log.lock().unwrap().push("mw-in".into());
                let res = next.run(c).await;
                log.lock().unwrap().push("mw-out".into());
                res.map(|r| r.header("x-mw", "1"))
            }
        }
    });
    app.get("/", move |c: Context| {
        let log = log2.clone();
        async move {
            log.lock().unwrap().push("handler".into());
            c.text("hi")
        }
    });
    let addr = spawn(app).await;

    let res = request(&addr, "GET", "/", b"", &[]).await;
    assert_eq!(res.status, 200);
    assert_eq!(res.header("x-mw"), Some("1"));
    assert_eq!(
        log.lock().unwrap().as_slice(),
        ["mw-in", "handler", "mw-out"]
    );
}

#[tokio::test]
async fn middleware_short_circuit_and_404() {
    let mut app = App::new();
    app.middleware(|c: Context, next: Next| async move {
        if c.path() == "/blocked" {
            return c.text("blocked");
        }
        next.run(c).await
    });
    app.get("/blocked", |c: Context| async move { c.text("handler") });
    let addr = spawn(app).await;

    let res = request(&addr, "GET", "/blocked", b"", &[]).await;
    assert_eq!(res.body, "blocked");

    let res = request(&addr, "GET", "/missing", b"", &[]).await;
    assert_eq!(res.status, 404);
}

#[tokio::test]
async fn router_local_middleware_only_on_its_routes() {
    let mut app = App::new();
    let api = Router::new()
        .middleware(|c: Context, next: Next| async move {
            next.run(c).await.map(|r| r.header("x-router", "1"))
        })
        .get("/a", |c: Context| async move { c.text("a") });
    app.route("/api", api);
    app.get("/b", |c: Context| async move { c.text("b") });
    let addr = spawn(app).await;

    let inside = request(&addr, "GET", "/api/a", b"", &[]).await;
    assert_eq!(inside.header("x-router"), Some("1"));

    let outside = request(&addr, "GET", "/b", b"", &[]).await;
    assert_eq!(outside.header("x-router"), None);
}

#[tokio::test]
async fn nested_router_mount() {
    let mut app = App::new();
    let v1 = Router::new().get("/ping", |c: Context| async move { c.text("pong") });
    let api = Router::new().route("/v1", v1);
    app.route("/api", api);
    let addr = spawn(app).await;

    let res = request(&addr, "GET", "/api/v1/ping", b"", &[]).await;
    assert_eq!(res.status, 200);
    assert_eq!(res.body, "pong");
}

#[tokio::test]
async fn form_parsing_and_missing_field() {
    let mut app = App::new();
    app.post("/form", |c: Context| async move {
        let name = c.form_str("name")?.to_string();
        let a = c.form_map().get("a").cloned().unwrap_or_default();
        c.json(json!({ "name": name, "a": a }))
    });
    let addr = spawn(app).await;

    let ok = request(
        &addr,
        "POST",
        "/form",
        b"name=ada+lovelace&a=1&a=2",
        &[("Content-Type", "application/x-www-form-urlencoded")],
    )
    .await;
    assert_eq!(ok.status, 200, "{}", ok.body);
    assert_eq!(ok.body, r#"{"a":"2","name":"ada lovelace"}"#);

    let missing = request(
        &addr,
        "POST",
        "/form",
        b"a=1",
        &[("Content-Type", "application/x-www-form-urlencoded")],
    )
    .await;
    assert_eq!(missing.status, 400);
    assert!(missing.body.contains("name"), "{}", missing.body);
}

#[tokio::test]
async fn state_errors_are_500() {
    let mut app = App::new();
    app.get("/s", |c: Context| async move {
        let _s = c.state::<String>()?;
        c.text("ok")
    });
    let addr = spawn(app).await;
    let res = request(&addr, "GET", "/s", b"", &[]).await;
    assert_eq!(res.status, 500);

    let mut app = App::new().with_state(42u32);
    app.get("/s", |c: Context| async move {
        let _s = c.state::<String>()?;
        c.text("ok")
    });
    let addr = spawn(app).await;
    let res = request(&addr, "GET", "/s", b"", &[]).await;
    assert_eq!(res.status, 500);
}

#[tokio::test]
async fn cors_simple_and_preflight_and_specific_origin() {
    let mut app = App::new();
    app.middleware(cors());
    app.get("/", |c: Context| async move { c.text("hi") });
    let addr = spawn(app).await;

    let simple = request(&addr, "GET", "/", b"", &[("Origin", "https://x.com")]).await;
    assert_eq!(simple.header("access-control-allow-origin"), Some("*"));

    let pre = request(
        &addr,
        "OPTIONS",
        "/",
        b"",
        &[
            ("Origin", "https://x.com"),
            ("Access-Control-Request-Method", "POST"),
            ("Access-Control-Request-Headers", "x-custom"),
        ],
    )
    .await;
    assert_eq!(pre.status, 204);
    assert_eq!(pre.header("access-control-allow-origin"), Some("*"));
    assert!(
        pre.header("access-control-allow-methods")
            .unwrap()
            .contains("POST")
    );
    assert_eq!(pre.header("access-control-allow-headers"), Some("x-custom"));

    let mut app = App::new();
    app.middleware(cors().allow_origin("https://ok.com"));
    app.get("/", |c: Context| async move { c.text("hi") });
    let addr = spawn(app).await;
    let denied = request(&addr, "GET", "/", b"", &[("Origin", "https://evil.com")]).await;
    assert_eq!(denied.header("access-control-allow-origin"), None);
    let allowed = request(&addr, "GET", "/", b"", &[("Origin", "https://ok.com")]).await;
    assert_eq!(
        allowed.header("access-control-allow-origin"),
        Some("https://ok.com")
    );
}

#[tokio::test]
async fn cors_headers_on_error_and_unmatched_responses() {
    let mut app = App::new();
    app.middleware(cors());
    app.get("/boom", |_c: Context| async move {
        Err::<Response, _>(Error::bad_request("nope"))
    });
    app.get("/", |c: Context| async move { c.text("hi") });
    let addr = spawn(app).await;
    let origin = [("Origin", "https://x.com")];

    let err = request(&addr, "GET", "/boom", b"", &origin).await;
    assert_eq!(err.status, 400);
    assert_eq!(err.header("access-control-allow-origin"), Some("*"));
    assert!(err.body.contains("nope"));

    let missing = request(&addr, "GET", "/missing", b"", &origin).await;
    assert_eq!(missing.status, 404);
    assert_eq!(missing.header("access-control-allow-origin"), Some("*"));

    let wrong_method = request(&addr, "POST", "/", b"", &origin).await;
    assert_eq!(wrong_method.status, 405);
    assert_eq!(
        wrong_method.header("access-control-allow-origin"),
        Some("*")
    );

    // No Origin header: no CORS headers, error still intact.
    let plain = request(&addr, "GET", "/boom", b"", &[]).await;
    assert_eq!(plain.status, 400);
    assert_eq!(plain.header("access-control-allow-origin"), None);
}

#[tokio::test]
async fn cors_wildcard_with_credentials_never_reflects_origin() {
    let mut app = App::new();
    app.middleware(cors().allow_origin("*").allow_credentials(true));
    app.get("/", |c: Context| async move { c.text("hi") });
    let addr = spawn(app).await;

    let evil = &[("Origin", "https://evil.example")];
    let simple = request(&addr, "GET", "/", b"", evil).await;
    assert_ne!(
        simple.header("access-control-allow-origin"),
        Some("https://evil.example")
    );
    assert_eq!(simple.header("access-control-allow-credentials"), None);

    let pre = request(
        &addr,
        "OPTIONS",
        "/",
        b"",
        &[
            ("Origin", "https://evil.example"),
            ("Access-Control-Request-Method", "GET"),
        ],
    )
    .await;
    assert_ne!(
        pre.header("access-control-allow-origin"),
        Some("https://evil.example")
    );
    assert_eq!(pre.header("access-control-allow-credentials"), None);
}

#[tokio::test]
async fn cors_credentials_with_explicit_origin_list_still_works() {
    let mut app = App::new();
    app.middleware(
        cors()
            .allow_origins(["https://ok.com", "https://also.com"])
            .allow_credentials(true),
    );
    app.get("/", |c: Context| async move { c.text("hi") });
    let addr = spawn(app).await;
    let ok = request(&addr, "GET", "/", b"", &[("Origin", "https://also.com")]).await;
    assert_eq!(
        ok.header("access-control-allow-origin"),
        Some("https://also.com")
    );
    assert_eq!(ok.header("access-control-allow-credentials"), Some("true"));
}

#[tokio::test]
async fn cors_vary_origin_sent_for_disallowed_origins_on_explicit_lists() {
    let mut app = App::new();
    app.middleware(cors().allow_origin("https://ok.com"));
    app.get("/", |c: Context| async move { c.text("hi") });
    let addr = spawn(app).await;

    let denied = request(&addr, "GET", "/", b"", &[("Origin", "https://evil.com")]).await;
    assert_eq!(denied.header("access-control-allow-origin"), None);
    assert_eq!(denied.header("vary"), Some("Origin"));
    let no_origin = request(&addr, "GET", "/", b"", &[]).await;
    assert_eq!(no_origin.header("vary"), Some("Origin"));
}

#[tokio::test]
async fn logger_middleware_smoke() {
    let mut app = App::new();
    app.middleware(logger());
    app.get("/", |c: Context| async move { c.text("hi") });
    let addr = spawn(app).await;
    let res = request(&addr, "GET", "/", b"", &[]).await;
    assert_eq!(res.status, 200);
}

#[tokio::test]
async fn static_files_serves_and_blocks_traversal() {
    let base = std::env::temp_dir().join(format!("kakuzu-p2-{}", std::process::id()));
    let public = base.join("public");
    std::fs::create_dir_all(&public).unwrap();
    std::fs::write(public.join("style.css"), "body { color: red; }").unwrap();
    std::fs::write(base.join("secret.txt"), "top secret").unwrap();

    let mut app = App::new();
    app.middleware(static_files(&public).prefix("/assets"));
    app.get("/assets/fallback.txt", |c: Context| async move {
        c.text("fallback route")
    });
    let addr = spawn(app).await;

    let css = request(&addr, "GET", "/assets/style.css", b"", &[]).await;
    assert_eq!(css.status, 200);
    assert_eq!(css.body, "body { color: red; }");
    assert!(css.header("content-type").unwrap().contains("text/css"));
    assert!(css.header("cache-control").unwrap().contains("max-age"));

    let traversal = request(&addr, "GET", "/assets/../secret.txt", b"", &[]).await;
    assert_eq!(traversal.status, 404);
    assert!(!traversal.body.contains("top secret"));

    let encoded = request(&addr, "GET", "/assets/%2e%2e/secret.txt", b"", &[]).await;
    assert_eq!(encoded.status, 404);
    assert!(!encoded.body.contains("top secret"));

    let fallback = request(&addr, "GET", "/assets/fallback.txt", b"", &[]).await;
    assert_eq!(fallback.body, "fallback route");

    let _ = std::fs::remove_dir_all(&base);
}

#[tokio::test]
async fn static_files_denies_dotfiles_by_default() {
    let base = std::env::temp_dir().join(format!("kakuzu-dot-{}", std::process::id()));
    let public = base.join("public");
    std::fs::create_dir_all(public.join(".git")).unwrap();
    std::fs::create_dir_all(public.join("sub")).unwrap();
    std::fs::create_dir_all(public.join(".well-known")).unwrap();
    std::fs::write(public.join("index.txt"), "hello").unwrap();
    std::fs::write(public.join(".env"), "SECRET=1").unwrap();
    std::fs::write(public.join(".git/config"), "[core]").unwrap();
    std::fs::write(public.join("sub/.hidden"), "hidden").unwrap();
    std::fs::write(public.join(".well-known/security.txt"), "contact").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(public.join(".env"), public.join("innocent.txt")).unwrap();

    let mut app = App::new();
    app.middleware(static_files(&public));
    let addr = spawn(app).await;

    let ok = request(&addr, "GET", "/index.txt", b"", &[]).await;
    assert_eq!(ok.status, 200);
    for path in [
        "/.env",
        "/%2eenv",
        "/%2Eenv",
        "/.git/config",
        "/%2egit/config",
        "/sub/.hidden",
        "/.well-known/security.txt",
        "/sub/../.env",
        "/innocent.txt",
    ] {
        let res = request(&addr, "GET", path, b"", &[]).await;
        assert_eq!(res.status, 404, "{path} must not be served");
        assert!(!res.body.contains("SECRET"), "{path} leaked");
        assert!(!res.body.contains("[core]"), "{path} leaked");
        assert!(!res.body.contains("contact"), "{path} leaked");
    }

    // Explicit opt-in serves them.
    let mut app = App::new();
    app.middleware(static_files(&public).dotfiles(true));
    let addr = spawn(app).await;
    let env = request(&addr, "GET", "/.env", b"", &[]).await;
    assert_eq!(env.status, 200);
    let wk = request(&addr, "GET", "/.well-known/security.txt", b"", &[]).await;
    assert_eq!(wk.status, 200);
    assert_eq!(wk.body, "contact");

    let _ = std::fs::remove_dir_all(&base);
}

#[tokio::test]
async fn static_files_etag_304_range_and_streaming() {
    let base = std::env::temp_dir().join(format!("kakuzu-cond-{}", std::process::id()));
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("digits.txt"), "0123456789").unwrap();
    std::fs::write(base.join("empty.txt"), "").unwrap();
    // 1 MiB + 3 bytes of ASCII, larger than one streaming chunk.
    let big: String = (0..(1024 * 1024 + 3))
        .map(|i| (b'a' + (i % 26) as u8) as char)
        .collect();
    std::fs::write(base.join("big.txt"), &big).unwrap();

    let mut app = App::new();
    app.middleware(static_files(&base));
    let addr = spawn(app).await;

    // Full response carries validators and Accept-Ranges.
    let full = request(&addr, "GET", "/digits.txt", b"", &[]).await;
    assert_eq!(full.status, 200);
    assert_eq!(full.body, "0123456789");
    assert_eq!(full.header("content-length"), Some("10"));
    assert_eq!(full.header("accept-ranges"), Some("bytes"));
    let etag = full.header("etag").expect("etag").to_string();
    let lm = full
        .header("last-modified")
        .expect("last-modified")
        .to_string();
    assert!(etag.starts_with("W/\""));
    assert!(lm.ends_with(" GMT"));

    // Large file streams intact.
    let bigres = request(&addr, "GET", "/big.txt", b"", &[]).await;
    assert_eq!(bigres.status, 200);
    assert_eq!(bigres.body.len(), big.len());
    assert!(bigres.body == big);

    // If-None-Match -> 304, no body, validators kept.
    let c304 = request(
        &addr,
        "GET",
        "/digits.txt",
        b"",
        &[("If-None-Match", &etag)],
    )
    .await;
    assert_eq!(c304.status, 304);
    assert_eq!(c304.body, "");
    assert_eq!(c304.header("etag"), Some(etag.as_str()));
    let star = request(&addr, "GET", "/digits.txt", b"", &[("If-None-Match", "*")]).await;
    assert_eq!(star.status, 304);
    let miss = request(
        &addr,
        "GET",
        "/digits.txt",
        b"",
        &[("If-None-Match", "\"nope\"")],
    )
    .await;
    assert_eq!(miss.status, 200);
    assert_eq!(miss.body, "0123456789");

    // If-Modified-Since: same date -> 304; older -> 200; ignored when INM present.
    let ims = request(
        &addr,
        "GET",
        "/digits.txt",
        b"",
        &[("If-Modified-Since", &lm)],
    )
    .await;
    assert_eq!(ims.status, 304);
    let old = request(
        &addr,
        "GET",
        "/digits.txt",
        b"",
        &[("If-Modified-Since", "Thu, 01 Jan 1970 00:00:00 GMT")],
    )
    .await;
    assert_eq!(old.status, 200);
    let both = request(
        &addr,
        "GET",
        "/digits.txt",
        b"",
        &[("If-None-Match", "\"nope\""), ("If-Modified-Since", &lm)],
    )
    .await;
    assert_eq!(both.status, 200);
    let junk = request(
        &addr,
        "GET",
        "/digits.txt",
        b"",
        &[("If-Modified-Since", "junk")],
    )
    .await;
    assert_eq!(junk.status, 200);

    // Ranges.
    let r = request(&addr, "GET", "/digits.txt", b"", &[("Range", "bytes=2-4")]).await;
    assert_eq!(r.status, 206);
    assert_eq!(r.body, "234");
    assert_eq!(r.header("content-range"), Some("bytes 2-4/10"));
    assert_eq!(r.header("content-length"), Some("3"));
    let r = request(&addr, "GET", "/digits.txt", b"", &[("Range", "bytes=7-")]).await;
    assert_eq!((r.status, r.body.as_str()), (206, "789"));
    let r = request(&addr, "GET", "/digits.txt", b"", &[("Range", "bytes=-2")]).await;
    assert_eq!((r.status, r.body.as_str()), (206, "89"));
    assert_eq!(r.header("content-range"), Some("bytes 8-9/10"));
    let r = request(
        &addr,
        "GET",
        "/digits.txt",
        b"",
        &[("Range", "bytes=8-999")],
    )
    .await;
    assert_eq!((r.status, r.body.as_str()), (206, "89"));
    let r = request(&addr, "GET", "/digits.txt", b"", &[("Range", "bytes=10-")]).await;
    assert_eq!(r.status, 416);
    assert_eq!(r.header("content-range"), Some("bytes */10"));
    assert_eq!(r.body, "");
    // Multi-range, malformed and non-bytes ranges are ignored (full 200).
    for bad in ["bytes=0-1,4-5", "bytes=x-y", "bytes=5-2", "items=0-1"] {
        let r = request(&addr, "GET", "/digits.txt", b"", &[("Range", bad)]).await;
        assert_eq!((r.status, r.body.as_str()), (200, "0123456789"), "{bad}");
    }
    // If-Range: stale date -> full body; matching date -> partial.
    let r = request(
        &addr,
        "GET",
        "/digits.txt",
        b"",
        &[
            ("Range", "bytes=0-1"),
            ("If-Range", "Thu, 01 Jan 1970 00:00:00 GMT"),
        ],
    )
    .await;
    assert_eq!((r.status, r.body.as_str()), (200, "0123456789"));
    let r = request(
        &addr,
        "GET",
        "/digits.txt",
        b"",
        &[("Range", "bytes=0-1"), ("If-Range", &lm)],
    )
    .await;
    assert_eq!((r.status, r.body.as_str()), (206, "01"));
    // Range into the middle of a large file.
    let start = 1024 * 1024 - 5;
    let r = request(
        &addr,
        "GET",
        "/big.txt",
        b"",
        &[("Range", &format!("bytes={start}-"))],
    )
    .await;
    assert_eq!(r.status, 206);
    assert_eq!(r.body, &big[start..]);
    // Empty file: any range is unsatisfiable, plain GET is fine.
    let r = request(&addr, "GET", "/empty.txt", b"", &[("Range", "bytes=0-0")]).await;
    assert_eq!(r.status, 416);
    let r = request(&addr, "GET", "/empty.txt", b"", &[]).await;
    assert_eq!((r.status, r.body.as_str()), (200, ""));

    // HEAD: headers and length, no body, Range ignored.
    let h = request(&addr, "HEAD", "/digits.txt", b"", &[("Range", "bytes=0-1")]).await;
    assert_eq!(h.status, 200);
    assert_eq!(h.header("content-length"), Some("10"));
    assert_eq!(h.body, "");

    let _ = std::fs::remove_dir_all(&base);
}

#[tokio::test]
async fn static_files_head_conditional_and_range_edges() {
    let base = std::env::temp_dir().join(format!("kakuzu-cond2-{}", std::process::id()));
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("digits.txt"), "0123456789").unwrap();
    std::fs::write(base.join("empty.txt"), "").unwrap();

    let mut app = App::new();
    app.middleware(static_files(&base));
    let addr = spawn(app).await;

    let full = request(&addr, "GET", "/digits.txt", b"", &[]).await;
    let etag = full.header("etag").expect("etag").to_string();
    let lm = full
        .header("last-modified")
        .expect("last-modified")
        .to_string();

    // HEAD + If-None-Match -> 304, no body.
    let h304 = request(
        &addr,
        "HEAD",
        "/digits.txt",
        b"",
        &[("If-None-Match", &etag)],
    )
    .await;
    assert_eq!(h304.status, 304);
    assert_eq!(h304.body, "");
    assert_eq!(h304.header("etag"), Some(etag.as_str()));

    // HEAD + If-Modified-Since -> 304.
    let hims = request(
        &addr,
        "HEAD",
        "/digits.txt",
        b"",
        &[("If-Modified-Since", &lm)],
    )
    .await;
    assert_eq!(hims.status, 304);
    assert_eq!(hims.body, "");

    // Single-byte range.
    let r = request(&addr, "GET", "/digits.txt", b"", &[("Range", "bytes=0-0")]).await;
    assert_eq!((r.status, r.body.as_str()), (206, "0"));
    assert_eq!(r.header("content-range"), Some("bytes 0-0/10"));

    // Open-ended from start on empty file is unsatisfiable.
    let r = request(&addr, "GET", "/empty.txt", b"", &[("Range", "bytes=0-")]).await;
    assert_eq!(r.status, 416);
    assert_eq!(r.header("content-range"), Some("bytes */0"));

    // Malformed/unknown range unit falls back to full body (explicit 200 choice).
    let r = request(&addr, "GET", "/digits.txt", b"", &[("Range", "garbage")]).await;
    assert_eq!((r.status, r.body.as_str()), (200, "0123456789"));

    let _ = std::fs::remove_dir_all(&base);
}

#[tokio::test]
async fn cookies_round_trip() {
    let mut app = App::new();
    app.post("/login", |c: Context| async move {
        c.text("ok").cookie(
            Cookie::new("session", "abc")
                .http_only(true)
                .same_site(SameSite::Lax),
        )
    });
    app.get("/me", |c: Context| async move {
        match c.cookie("session") {
            Some(v) => c.text(v.to_string()),
            None => Err(Error::unauthorized("login required")),
        }
    });
    let addr = spawn(app).await;

    let login = request(&addr, "POST", "/login", b"", &[]).await;
    let set_cookie = login.header("set-cookie").unwrap().to_string();
    assert!(set_cookie.contains("session=abc"), "{set_cookie}");
    assert!(set_cookie.contains("HttpOnly"), "{set_cookie}");
    assert!(set_cookie.contains("SameSite=Lax"), "{set_cookie}");

    let me = request(&addr, "GET", "/me", b"", &[("Cookie", "session=abc")]).await;
    assert_eq!(me.body, "abc");

    let anon = request(&addr, "GET", "/me", b"", &[]).await;
    assert_eq!(anon.status, 401);
}

#[tokio::test]
async fn cookie_attribute_injection_is_rejected() {
    let mut app = App::new();
    app.get("/pref", |c: Context| async move {
        let theme = c.query_str("theme")?.to_string();
        c.text("ok").cookie(Cookie::new("theme", theme))
    });
    let addr = spawn(app).await;

    let fine = request(&addr, "GET", "/pref?theme=dark", b"", &[]).await;
    assert_eq!(fine.status, 200);
    assert!(
        fine.header("set-cookie")
            .unwrap()
            .starts_with("theme=dark;")
    );

    let evil = request(
        &addr,
        "GET",
        "/pref?theme=x%3B%20Domain%3Devil.example",
        b"",
        &[],
    )
    .await;
    assert_eq!(evil.status, 500);
    assert_eq!(evil.header("set-cookie"), None);
}

#[tokio::test]
async fn json_body_without_content_type_is_lenient() {
    #[derive(serde::Deserialize)]
    struct In {
        name: String,
    }
    let mut app = App::new();
    app.post("/j", |c: Context| async move {
        let v: In = c.body_json().await?;
        c.text(v.name)
    });
    let addr = spawn(app).await;

    let res = request(&addr, "POST", "/j", br#"{"name":"ada"}"#, &[]).await;
    assert_eq!(res.status, 200);
    assert_eq!(res.body, "ada");

    let bad_utf8 = request(
        &addr,
        "POST",
        "/j",
        &[0xff, 0xfe],
        &[("Content-Type", "application/json")],
    )
    .await;
    assert_eq!(bad_utf8.status, 400);
}
