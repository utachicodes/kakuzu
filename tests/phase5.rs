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
