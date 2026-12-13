//! Honest, reproducible benchmarks. See docs/benchmarks.md for method
//! and results. Run with:
//!
//! ```text
//! cargo bench --bench perf
//! ```

use std::time::Duration;

use criterion::{Criterion, criterion_group, criterion_main};
use kakuzu::prelude::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

struct Client {
    stream: TcpStream,
    buf: Vec<u8>,
}

impl Client {
    async fn connect(addr: &str) -> Self {
        let stream = TcpStream::connect(addr).await.unwrap();
        let _ = stream.set_nodelay(true);
        Self {
            stream,
            buf: Vec::new(),
        }
    }

    async fn request(&mut self, path: &str) -> usize {
        let req =
            format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: keep-alive\r\n\r\n");
        self.stream.write_all(req.as_bytes()).await.unwrap();
        loop {
            if let Some(end) = find_headers_end(&self.buf) {
                let head = String::from_utf8_lossy(&self.buf[..end]).into_owned();
                let len = head
                    .lines()
                    .find_map(|l| {
                        l.to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                    })
                    .unwrap_or(0);
                let total = end + 4 + len;
                if self.buf.len() >= total {
                    self.buf.drain(..total);
                    return total;
                }
            }
            let mut chunk = [0u8; 8192];
            let n = self.stream.read(&mut chunk).await.unwrap();
            assert!(n > 0, "connection closed mid-response");
            self.buf.extend_from_slice(&chunk[..n]);
        }
    }
}

fn find_headers_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

async fn kakuzu_addr() -> String {
    let mut app = App::new();
    app.get("/", |c: Context| async move {
        c.json(json!({ "hello": "world" }))
    });
    app.get("/page", |c: Context| async move {
        c.html("<html><body><h1>hi</h1></body></html>")
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        let _ = app.serve(listener).await;
    });
    addr
}

async fn axum_addr() -> String {
    async fn root() -> axum::Json<serde_json::Value> {
        axum::Json(serde_json::json!({ "hello": "world" }))
    }
    async fn page() -> axum::response::Html<&'static str> {
        axum::response::Html("<html><body><h1>hi</h1></body></html>")
    }
    let app = axum::Router::new()
        .route("/", axum::routing::get(root))
        .route("/page", axum::routing::get(page));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    addr
}

async fn actix_addr() -> String {
    async fn root() -> actix_web::web::Json<serde_json::Value> {
        actix_web::web::Json(serde_json::json!({ "hello": "world" }))
    }
    async fn page() -> actix_web::HttpResponse {
        actix_web::HttpResponse::Ok()
            .content_type("text/html")
            .body("<html><body><h1>hi</h1></body></html>")
    }
    let server = actix_web::HttpServer::new(|| {
        actix_web::App::new()
            .route("/", actix_web::web::get().to(root))
            .route("/page", actix_web::web::get().to(page))
    })
    .bind("127.0.0.1:0")
    .unwrap();
    let addr = server.addrs()[0].to_string();
    tokio::spawn(server.run());
    addr
}

fn bench_routes(c: &mut Criterion) {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let (kaddr, aaddr, taddr) =
        rt.block_on(async { (kakuzu_addr().await, axum_addr().await, actix_addr().await) });

    let mut group = c.benchmark_group("framework");
    group
        .sample_size(20)
        .measurement_time(Duration::from_secs(5))
        .warm_up_time(Duration::from_secs(1));

    group.bench_function("kakuzu json", |b| {
        let mut client = rt.block_on(Client::connect(&kaddr));
        b.iter(|| rt.block_on(client.request("/")));
    });
    group.bench_function("axum json", |b| {
        let mut client = rt.block_on(Client::connect(&aaddr));
        b.iter(|| rt.block_on(client.request("/")));
    });
    group.bench_function("actix json", |b| {
        let mut client = rt.block_on(Client::connect(&taddr));
        b.iter(|| rt.block_on(client.request("/")));
    });
    group.bench_function("kakuzu page", |b| {
        let mut client = rt.block_on(Client::connect(&kaddr));
        b.iter(|| rt.block_on(client.request("/page")));
    });
    group.bench_function("axum page", |b| {
        let mut client = rt.block_on(Client::connect(&aaddr));
        b.iter(|| rt.block_on(client.request("/page")));
    });
    group.bench_function("actix page", |b| {
        let mut client = rt.block_on(Client::connect(&taddr));
        b.iter(|| rt.block_on(client.request("/page")));
    });
    group.finish();
}

criterion_group!(benches, bench_routes);
criterion_main!(benches);
