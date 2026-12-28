use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

async fn spawn() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = kakuzu_site::app();
    tokio::spawn(async move {
        let _ = app.serve(listener).await;
    });
    format!("127.0.0.1:{}", addr.port())
}

async fn get(addr: &str, path: &str) -> (u16, Vec<(String, String)>, String) {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let req = format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).await.unwrap();
    let mut buf = Vec::new();
    tokio::time::timeout(
        std::time::Duration::from_secs(5),
        stream.read_to_end(&mut buf),
    )
    .await
    .unwrap()
    .unwrap();
    let text = String::from_utf8_lossy(&buf).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((text.as_str(), ""));
    let status: u16 = head
        .lines()
        .next()
        .unwrap_or("")
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let headers = head
        .lines()
        .skip(1)
        .filter_map(|l| {
            l.split_once(':')
                .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        })
        .collect();
    (status, headers, body.to_string())
}

#[tokio::test]
async fn home_page_renders() {
    let addr = spawn().await;
    let (status, headers, body) = get(&addr, "/").await;
    assert_eq!(status, 200);
    let ct = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-type"))
        .map(|(_, v)| v.clone())
        .unwrap_or_default();
    assert!(ct.contains("text/html"), "{ct}");
    assert!(body.starts_with("<!DOCTYPE html>"), "{}", &body[..80]);
    // Hero should communicate the new value prop (no "Blood" branding).
    assert!(
        body.contains("without the JavaScript tax")
            && body.contains("fullstack framework")
            && body.contains("server-rendered pages"),
        "hero missing"
    );
    assert!(body.contains("Alpha"), "alpha status missing");
    assert!(
        body.contains("0 B JS on plain pages"),
        "no-JS claim missing"
    );
    assert!(body.contains("674 B"), "island size missing");
    assert!(body.contains("~22,532 req/s"), "benchmark missing");
    assert!(body.contains("1 binary"), "deploy artifact missing");
    assert!(
        body.contains("Post-quantum transport"),
        "security note missing"
    );
    assert!(body.contains("not audited"), "security caveat missing");
    assert!(body.contains("kakuzu.css"), "stylesheet link missing");
    assert!(body.contains("app.listen(3000)"), "code block missing");
    assert!(
        body.contains("github.com/utachicodes/kakuzu"),
        "repo link missing"
    );
    assert!(!body.contains("<script"), "home page should ship no JS");
}

#[tokio::test]
async fn components_gallery_renders_live() {
    let addr = spawn().await;
    let (status, _headers, body) = get(&addr, "/components").await;
    assert_eq!(status, 200);
    assert!(
        body.contains("<title>Components - Kakuzu</title>"),
        "{}",
        &body[..200]
    );
    for needle in [
        "kk-badge",
        "kk-btn-primary",
        "kk-btn-danger",
        "kk-field-email",
        "aria-invalid",
        "kk-table",
        "kk-alert-success",
        r#"data-kakuzu-island="counter""#,
        "/assets/kakuzu-islands.js",
        "&lt;Badge label=", // source shown escaped next to the live demo
    ] {
        assert!(body.contains(needle), "missing {needle} in gallery page");
    }

    let (js_status, _h, js) = get(&addr, "/assets/kakuzu-islands.js").await;
    assert_eq!(js_status, 200);
    assert!(js.contains("data-counter-delta"));
}

#[tokio::test]
async fn getting_started_page_renders() {
    let addr = spawn().await;
    let (status, _h, body) = get(&addr, "/getting-started").await;
    assert_eq!(status, 200);
    assert!(
        body.contains("<title>Getting started - Kakuzu</title>"),
        "{}",
        &body[..200]
    );
    // Source install is the documented alpha path.
    assert!(
        body.contains("cargo install --path crates/kakuzu-cli"),
        "source install command missing"
    );
    assert!(
        body.contains("kakuzu --version"),
        "install confirmation missing"
    );
    assert!(body.contains("kakuzu new my-app"), "scaffold step missing");
    assert!(body.contains("kakuzu dev"), "dev loop step missing");
    assert!(
        body.contains("app.listen(3000)"),
        "first route snippet missing"
    );
    assert!(body.contains("&lt;Layout"), "page snippet not escaped");
}

#[tokio::test]
async fn docs_page_renders() {
    let addr = spawn().await;
    let (status, _h, body) = get(&addr, "/docs").await;
    assert_eq!(status, 200);
    assert!(
        body.contains("<title>Docs - Kakuzu</title>"),
        "{}",
        &body[..200]
    );
    assert!(body.contains("Coming from Next.js"));
    assert!(body.contains("Benchmarks vs Axum"));
    assert!(body.contains("docs/migrations/nextjs.md"));
    assert!(body.contains("cargo doc --open"));
    // Shared nav marks Docs current on this page only.
    assert!(
        body.contains(r#"href="/docs" aria-current="page""#),
        "nav active state missing"
    );
}

#[tokio::test]
async fn combined_stylesheet_served() {
    let addr = spawn().await;
    let (status, headers, body) = get(&addr, "/assets/kakuzu.css").await;
    assert_eq!(status, 200);
    let ct = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-type"))
        .map(|(_, v)| v.clone())
        .unwrap_or_default();
    assert!(ct.contains("text/css"), "{ct}");
    assert!(body.contains(".kk-btn"), "default stylesheet missing");
    assert!(body.contains(".kk-hero"), "site stylesheet missing");
}
