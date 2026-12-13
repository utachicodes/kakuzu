use kakuzu::prelude::*;

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = App::new();

    // Server-sent events: a tick every 500ms. Try:
    //   curl -N http://localhost:3000/clock
    app.get("/clock", |c: Context| async move {
        let (tx, rx) = tokio::sync::mpsc::channel(32);
        tokio::spawn(async move {
            let mut i = 0u64;
            loop {
                i += 1;
                if tx.send(SseEvent::data(i.to_string())).await.is_err() {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            }
        });
        c.sse(rx)
    });

    // WebSockets: echo every text message back with an "echo:" prefix.
    app.get("/ws", |c: Context| async move {
        c.web_socket(|mut ws: WebSocket| async move {
            while let Some(text) = ws.recv_text().await {
                if ws.send_text(format!("echo:{text}")).await.is_err() {
                    break;
                }
            }
        })
    });

    app.listen(3000).await
}
