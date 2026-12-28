//! Network-server limits: header/body read timeouts and the
//! connection cap. These tests talk to a real listener with raw
//! sockets, because the failure modes are about slow peers.

use std::time::{Duration, Instant};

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

fn app() -> App {
    let mut app = App::new();
    app.get("/", |c: Context| async move { c.text("ok") });
    app.post("/echo", |c: Context| async move {
        let body = c.body_bytes();
        c.text(format!("{}", body.len()))
    });
    app
}

/// Read until EOF, failing the test if the server never closes.
async fn read_to_close(stream: &mut TcpStream, within: Duration) -> String {
    let mut buf = Vec::new();
    tokio::time::timeout(within, stream.read_to_end(&mut buf))
        .await
        .expect("server kept the connection open")
        .ok();
    String::from_utf8_lossy(&buf).into_owned()
}

#[tokio::test]
async fn silent_connection_is_closed() {
    let addr = spawn(app().header_read_timeout(Duration::from_millis(300))).await;
    let mut stream = TcpStream::connect(&addr).await.unwrap();
    let started = Instant::now();
    read_to_close(&mut stream, Duration::from_secs(5)).await;
    assert!(started.elapsed() < Duration::from_secs(4));
}

#[tokio::test]
async fn stalled_request_head_is_closed() {
    let addr = spawn(app().header_read_timeout(Duration::from_millis(300))).await;
    let mut stream = TcpStream::connect(&addr).await.unwrap();
    stream
        .write_all(b"GET / HTTP/1.1\r\nHost: x\r\n")
        .await
        .unwrap();
    read_to_close(&mut stream, Duration::from_secs(5)).await;
}

#[tokio::test]
async fn idle_keep_alive_connection_is_closed() {
    let addr = spawn(app().header_read_timeout(Duration::from_millis(300))).await;
    let mut stream = TcpStream::connect(&addr).await.unwrap();
    stream
        .write_all(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n")
        .await
        .unwrap();
    // The first request is answered normally and the socket stays open...
    let mut first = [0u8; 12];
    stream.read_exact(&mut first).await.unwrap();
    assert_eq!(&first, b"HTTP/1.1 200");
    // ...but the idle wait for a second request is bounded.
    read_to_close(&mut stream, Duration::from_secs(5)).await;
}

#[tokio::test]
async fn stalled_request_body_gets_408() {
    let addr = spawn(
        app()
            .header_read_timeout(Duration::from_secs(30))
            .read_timeout(Duration::from_millis(300)),
    )
    .await;
    let mut stream = TcpStream::connect(&addr).await.unwrap();
    stream
        .write_all(b"POST /echo HTTP/1.1\r\nHost: x\r\nContent-Length: 100\r\n\r\nx")
        .await
        .unwrap();
    let mut buf = vec![0u8; 12];
    tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut buf))
        .await
        .expect("no response to a stalled body")
        .unwrap();
    assert_eq!(&buf, b"HTTP/1.1 408");
}

#[tokio::test]
async fn trickled_body_hits_the_total_deadline() {
    let addr = spawn(app().read_timeout(Duration::from_millis(400))).await;
    let mut stream = TcpStream::connect(&addr).await.unwrap();
    stream
        .write_all(b"POST /echo HTTP/1.1\r\nHost: x\r\nContent-Length: 100\r\n\r\n")
        .await
        .unwrap();
    // One byte every 150ms never finishes within the 400ms deadline.
    let writer = async {
        for _ in 0..20 {
            if stream.write_all(b"x").await.is_err() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
    };
    let started = Instant::now();
    let _ = tokio::time::timeout(Duration::from_secs(2), writer).await;
    let mut buf = vec![0u8; 12];
    tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut buf))
        .await
        .expect("no response to a trickled body")
        .unwrap();
    assert_eq!(&buf, b"HTTP/1.1 408");
    assert!(started.elapsed() < Duration::from_secs(4));
}

#[tokio::test]
async fn fast_requests_are_unaffected() {
    let addr = spawn(
        app()
            .header_read_timeout(Duration::from_millis(500))
            .read_timeout(Duration::from_millis(500)),
    )
    .await;
    let mut stream = TcpStream::connect(&addr).await.unwrap();
    stream
        .write_all(
            b"POST /echo HTTP/1.1\r\nHost: x\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc",
        )
        .await
        .unwrap();
    let text = read_to_close(&mut stream, Duration::from_secs(5)).await;
    assert!(text.starts_with("HTTP/1.1 200"), "{text}");
    assert!(text.ends_with('3'), "{text}");
}

#[tokio::test]
async fn connection_cap_queues_excess_clients_until_a_slot_frees() {
    let addr = spawn(
        app()
            .max_connections(2)
            .header_read_timeout(Duration::from_secs(30)),
    )
    .await;
    // Two silent clients take both slots.
    let hold_a = TcpStream::connect(&addr).await.unwrap();
    let _hold_b = TcpStream::connect(&addr).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;

    let mut third = TcpStream::connect(&addr).await.unwrap();
    third
        .write_all(b"GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n")
        .await
        .unwrap();
    let mut probe = [0u8; 1];
    let early = tokio::time::timeout(Duration::from_millis(400), third.read(&mut probe)).await;
    assert!(early.is_err(), "third client was served over the cap");

    // Freeing one slot lets the queued client through.
    drop(hold_a);
    let text = read_to_close(&mut third, Duration::from_secs(5)).await;
    assert!(text.starts_with("HTTP/1.1 200"), "{text}");
}
