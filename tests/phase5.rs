use futures_util::{SinkExt, StreamExt};
use kakuzu::prelude::*;
use kakuzu::validation::{check, required};
use serde::Deserialize;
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

async fn raw_get(addr: &str, path: &str) -> String {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let req = format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).await.unwrap();
    let mut buf = Vec::new();
    tokio::time::timeout(
        std::time::Duration::from_secs(5),
        stream.read_to_end(&mut buf),
    )
    .await
    .expect("timed out reading response")
    .unwrap();
    String::from_utf8_lossy(&buf).into_owned()
}

#[tokio::test]
async fn test_client_get_and_builder_post() {
    let mut app = App::new();
    app.get("/users/:id", |c: Context| async move {
        let id: u32 = c.param("id")?;
        c.json(json!({ "id": id }))
    });
    app.post("/users", |c: Context| async move {
        let body = c.body_json::<serde_json::Value>().await?;
        c.status(201).json(body)
    });

    let res = app.request("/users/42").await;
    assert_eq!(res.status().as_u16(), 200);
    assert_eq!(res.json::<serde_json::Value>().unwrap()["id"], 42);

    let res = app
        .request_builder("POST", "/users")
        .json(&json!({ "name": "ada" }))
        .send()
        .await;
    assert_eq!(res.status().as_u16(), 201);
    assert_eq!(res.json::<serde_json::Value>().unwrap()["name"], "ada");

    let res = app.request("/missing?x=1").await;
    assert_eq!(res.status().as_u16(), 404);
}

#[derive(Deserialize)]
struct Signup {
    name: String,
    age: i32,
}

impl Validate for Signup {
    fn validate(&self) -> Vec<(String, String)> {
        let mut errors = Vec::new();
        required(&mut errors, "name", &self.name);
        check(&mut errors, self.age > 0, "age", "must be positive");
        errors
    }
}

#[tokio::test]
async fn validation_endpoint() {
    let mut app = App::new();
    app.post("/signup", |c: Context| async move {
        let user: Signup = c.body_json_validated().await?;
        c.text(user.name)
    });

    let bad = app
        .request_builder("POST", "/signup")
        .json(&json!({ "name": "", "age": -1 }))
        .send()
        .await;
    assert_eq!(bad.status().as_u16(), 400);
    assert!(bad.text().contains("name: is required"), "{}", bad.text());
    assert!(
        bad.text().contains("age: must be positive"),
        "{}",
        bad.text()
    );

    let good = app
        .request_builder("POST", "/signup")
        .json(&json!({ "name": "ada", "age": 36 }))
        .send()
        .await;
    assert_eq!(good.status().as_u16(), 200);
    assert_eq!(good.text(), "ada");
}

fn events_app() -> App {
    let mut app = App::new();
    app.get("/events", |c: Context| async move {
        let (tx, rx) = tokio::sync::mpsc::channel(32);
        tokio::spawn(async move {
            let _ = tx.send(SseEvent::data("tick 1")).await;
            let _ = tx.send(SseEvent::event("clock", "tick 2").id("7")).await;
            let _ = tx.send(SseEvent::data("done")).await;
        });
        c.sse(rx)
    });
    app
}

#[tokio::test]
async fn sse_over_http_and_test_client() {
    let addr = spawn(events_app()).await;
    let raw = raw_get(&addr, "/events").await;
    assert!(raw.contains("text/event-stream"), "{raw}");
    assert!(raw.contains("data: tick 1"), "{raw}");
    assert!(raw.contains("event: clock"), "{raw}");
    assert!(raw.contains("data: tick 2"), "{raw}");
    assert!(raw.contains("id: 7"), "{raw}");
    assert!(raw.contains("data: done"), "{raw}");

    let res = events_app().request("/events").await;
    assert_eq!(res.status().as_u16(), 200);
    assert!(
        res.header("content-type")
            .unwrap()
            .contains("text/event-stream")
    );
    assert!(res.text().contains("data: tick 1"), "{}", res.text());
}

#[tokio::test]
async fn websocket_echo() {
    let mut app = App::new();
    app.get("/ws", |c: Context| async move {
        c.web_socket(|mut ws: WebSocket| async move {
            while let Some(text) = ws.recv_text().await {
                if ws.send_text(format!("echo:{text}")).await.is_err() {
                    break;
                }
            }
        })
    });
    let addr = spawn(app).await;

    let url = format!("ws://{addr}/ws");
    let (mut client, _) = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        tokio_tungstenite::connect_async(&url),
    )
    .await
    .expect("connect timed out")
    .expect("websocket connect failed");

    client
        .send(tokio_tungstenite::tungstenite::Message::Text(
            "hello".into(),
        ))
        .await
        .unwrap();
    let reply = tokio::time::timeout(std::time::Duration::from_secs(5), client.next())
        .await
        .expect("recv timed out")
        .expect("stream ended")
        .unwrap();
    match reply {
        tokio_tungstenite::tungstenite::Message::Text(t) => assert_eq!(t.to_string(), "echo:hello"),
        other => panic!("expected text echo, got {other:?}"),
    }
    let _ = client.close(None).await;
}

#[tokio::test]
async fn counter_island_and_script_route() {
    let mut app = App::new();
    app.get("/", |c: Context| async move {
        c.html(html! {
            <Layout title="Islands">
                <Counter initial={2} label="Count" />
                <script src="/assets/kakuzu-islands.js" defer=true></script>
            </Layout>
        })
    });
    app.get("/assets/kakuzu-islands.js", |c: Context| async move {
        c.bytes(islands_script(), "text/javascript; charset=utf-8")
    });

    let res = app.request("/").await;
    assert_eq!(res.status().as_u16(), 200);
    assert!(
        res.text().contains(r#"data-kakuzu-island="counter""#),
        "{}",
        res.text()
    );
    assert!(res.text().contains(">2</span>"), "{}", res.text());

    let js = app.request("/assets/kakuzu-islands.js").await;
    assert_eq!(js.status().as_u16(), 200);
    assert!(
        js.text().contains("data-kakuzu-island"),
        "script missing island wiring"
    );
}

fn ws_request(addr: &str, extra: &str) -> String {
    format!(
        "GET /ws HTTP/1.1\r\nHost: {addr}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n{extra}\r\n"
    )
}

async fn ws_status(addr: &str, req: String) -> String {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(req.as_bytes()).await.unwrap();
    let mut buf = vec![0u8; 1024];
    let n = tokio::time::timeout(std::time::Duration::from_secs(5), stream.read(&mut buf))
        .await
        .expect("timed out")
        .unwrap();
    String::from_utf8_lossy(&buf[..n]).into_owned()
}

fn origin_app() -> App {
    let mut app = App::new();
    app.get("/ws", |c: Context| async move {
        c.web_socket_with(
            WebSocketOptions::new().allowed_origins(["https://app.example.com"]),
            |_ws: WebSocket| async move {},
        )
    });
    app
}

#[tokio::test]
async fn websocket_rejects_bad_handshake_headers() {
    let addr = spawn(origin_app()).await;
    // Missing Sec-WebSocket-Version -> 426 advertising version 13.
    let res = ws_status(&addr, ws_request(&addr, "")).await;
    assert!(res.starts_with("HTTP/1.1 426"), "{res}");
    assert!(
        res.to_lowercase().contains("sec-websocket-version: 13"),
        "{res}"
    );
    // Missing Upgrade/Connection -> 400.
    let plain = format!(
        "GET /ws HTTP/1.1\r\nHost: {addr}\r\nSec-WebSocket-Key: abc\r\n\
         Sec-WebSocket-Version: 13\r\nConnection: close\r\n\r\n"
    );
    let res = ws_status(&addr, plain).await;
    assert!(res.starts_with("HTTP/1.1 400"), "{res}");
}

#[tokio::test]
async fn websocket_origin_allow_list() {
    let addr = spawn(origin_app()).await;
    let ok = "Sec-WebSocket-Version: 13\r\n";
    let res = ws_status(
        &addr,
        ws_request(&addr, &format!("{ok}Origin: https://evil.example\r\n")),
    )
    .await;
    assert!(res.starts_with("HTTP/1.1 403"), "{res}");
    let res = ws_status(
        &addr,
        ws_request(&addr, &format!("{ok}Origin: https://app.example.com\r\n")),
    )
    .await;
    assert!(res.starts_with("HTTP/1.1 101"), "{res}");
    // No Origin header (non-browser client) is allowed.
    let res = ws_status(&addr, ws_request(&addr, ok)).await;
    assert!(res.starts_with("HTTP/1.1 101"), "{res}");
}

#[tokio::test]
async fn websocket_message_limit_follows_body_limit() {
    let mut app = App::new().body_limit(1024);
    app.get("/ws", |c: Context| async move {
        c.web_socket(|mut ws: WebSocket| async move {
            while let Some(Ok(msg)) = ws.recv().await {
                if ws.send(msg).await.is_err() {
                    break;
                }
            }
        })
    });
    let addr = spawn(app).await;
    let (mut client, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/ws"))
        .await
        .unwrap();
    client
        .send(tokio_tungstenite::tungstenite::Message::Binary(
            vec![1u8; 512].into(),
        ))
        .await
        .unwrap();
    let reply = tokio::time::timeout(std::time::Duration::from_secs(5), client.next())
        .await
        .expect("recv timed out")
        .expect("stream ended")
        .unwrap();
    assert!(matches!(reply, tokio_tungstenite::tungstenite::Message::Binary(b) if b.len() == 512));
    // Over the limit: the server drops the connection instead of echoing.
    let _ = client
        .send(tokio_tungstenite::tungstenite::Message::Binary(
            vec![2u8; 4096].into(),
        ))
        .await;
    let next = tokio::time::timeout(std::time::Duration::from_secs(5), client.next())
        .await
        .expect("recv timed out");
    assert!(
        !matches!(
            next,
            Some(Ok(tokio_tungstenite::tungstenite::Message::Binary(_)))
        ),
        "oversize message was echoed: {next:?}"
    );
}

async fn ws_handshake_raw(addr: &str, extra: &str) -> tokio::net::TcpStream {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let req = ws_request(addr, &format!("Sec-WebSocket-Version: 13\r\n{extra}"));
    stream.write_all(req.as_bytes()).await.unwrap();
    let mut buf = vec![0u8; 1024];
    let n = tokio::time::timeout(std::time::Duration::from_secs(5), stream.read(&mut buf))
        .await
        .expect("handshake timed out")
        .unwrap();
    let res = String::from_utf8_lossy(&buf[..n]).into_owned();
    assert!(res.starts_with("HTTP/1.1 101"), "handshake failed: {res}");
    stream
}

fn masked_client_frame(opcode: u8, payload: &[u8], fin: bool) -> Vec<u8> {
    let mut out = Vec::new();
    let b0 = (if fin { 0x80 } else { 0x00 }) | (opcode & 0x0f);
    out.push(b0);
    let mask_bit = 0x80u8;
    let len = payload.len();
    if len < 126 {
        out.push(mask_bit | (len as u8));
    } else if len <= u16::MAX as usize {
        out.push(mask_bit | 126);
        out.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        out.push(mask_bit | 127);
        out.extend_from_slice(&(len as u64).to_be_bytes());
    }
    let mask = [0x11u8, 0x22, 0x33, 0x44];
    out.extend_from_slice(&mask);
    for (i, b) in payload.iter().enumerate() {
        out.push(b ^ mask[i % 4]);
    }
    out
}

#[tokio::test]
async fn websocket_rejects_wrong_version_and_missing_key() {
    let addr = spawn(origin_app()).await;
    let wrong_version = ws_request(&addr, "Sec-WebSocket-Version: 8\r\n");
    let res = ws_status(&addr, wrong_version).await;
    assert!(res.starts_with("HTTP/1.1 426"), "{res}");
    assert!(
        res.to_lowercase().contains("sec-websocket-version: 13"),
        "{res}"
    );

    let missing_key = format!(
        "GET /ws HTTP/1.1\r\nHost: {addr}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Version: 13\r\n\r\n"
    );
    let res = ws_status(&addr, missing_key).await;
    assert!(res.starts_with("HTTP/1.1 400"), "{res}");
}

#[tokio::test]
async fn websocket_rejects_non_utf8_text_frame() {
    let mut app = App::new().body_limit(1024);
    app.get("/ws", |c: Context| async move {
        c.web_socket(|mut ws: WebSocket| async move {
            while let Some(Ok(msg)) = ws.recv().await {
                let _ = ws.send(msg).await;
            }
        })
    });
    let addr = spawn(app).await;
    let mut stream = ws_handshake_raw(&addr, "").await;
    // opcode 0x1 = text, payload is invalid UTF-8
    let frame = masked_client_frame(0x1, &[0xff, 0xfe, 0xfd], true);
    stream.write_all(&frame).await.unwrap();
    let mut buf = vec![0u8; 1024];
    let n = tokio::time::timeout(std::time::Duration::from_secs(5), stream.read(&mut buf))
        .await
        .expect("timed out")
        .unwrap();
    // Server should close/error the connection; it must not echo back a text frame payload.
    // A close frame (opcode 0x8) or EOF is acceptable.
    assert!(
        n == 0
            || buf[..n].contains(&0x88)
            || !buf[..n].windows(3).any(|w| w == [0xff, 0xfe, 0xfd]),
        "server echoed invalid utf8: {:?}",
        &buf[..n]
    );
}

#[tokio::test]
async fn websocket_custom_options_limit_overrides_body_limit() {
    let mut app = App::new().body_limit(1024 * 1024);
    app.get("/ws", |c: Context| async move {
        c.web_socket_with(
            WebSocketOptions::new()
                .max_message_size(64)
                .max_frame_size(64),
            |mut ws: WebSocket| async move {
                while let Some(Ok(msg)) = ws.recv().await {
                    let _ = ws.send(msg).await;
                }
            },
        )
    });
    let addr = spawn(app).await;
    let (mut client, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/ws"))
        .await
        .unwrap();
    let _ = client
        .send(tokio_tungstenite::tungstenite::Message::Binary(
            vec![7u8; 256].into(),
        ))
        .await;
    let next = tokio::time::timeout(std::time::Duration::from_secs(5), client.next())
        .await
        .expect("recv timed out");
    assert!(
        !matches!(
            next,
            Some(Ok(tokio_tungstenite::tungstenite::Message::Binary(_)))
        ),
        "oversize message was echoed despite custom limit: {next:?}"
    );
}

#[tokio::test]
async fn websocket_rejects_oversized_fragmented_message() {
    let mut app = App::new().body_limit(128);
    app.get("/ws", |c: Context| async move {
        c.web_socket(|mut ws: WebSocket| async move {
            while let Some(Ok(msg)) = ws.recv().await {
                let _ = ws.send(msg).await;
            }
        })
    });
    let addr = spawn(app).await;
    let mut stream = ws_handshake_raw(&addr, "").await;
    // Two binary fragments that together exceed the 128-byte limit when reassembled.
    let first = masked_client_frame(0x2, &[1u8; 80], false); // FIN=0, binary
    let cont = masked_client_frame(0x0, &[2u8; 80], true); // FIN=1, continuation
    stream.write_all(&first).await.unwrap();
    stream.write_all(&cont).await.unwrap();
    // Read any response; server should close/fail, not echo a binary message of 160 bytes.
    let mut buf = vec![0u8; 2048];
    let read = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        let mut total = 0usize;
        loop {
            match stream.read(&mut buf[total..]).await {
                Ok(0) | Err(_) => break total,
                Ok(n) => {
                    total += n;
                    if total >= buf.len() {
                        break total;
                    }
                }
            }
        }
    })
    .await
    .expect("timed out");
    let got = &buf[..read];
    // Must not contain an unmasked echo of our 160-byte payload (server frames aren't masked).
    assert!(
        !got.windows(160)
            .any(|w| w.iter().all(|b| *b == 1 || *b == 2)),
        "oversized fragmented message was echoed"
    );
}
