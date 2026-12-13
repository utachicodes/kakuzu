#![allow(non_snake_case)]

use std::sync::Mutex;

use kakuzu::prelude::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

#[derive(Debug, Default)]
struct WidgetProps {
    label: String,
    #[allow(dead_code)]
    children: Element,
}

fn Widget(props: WidgetProps) -> Element {
    html! { <span class="widget">{ props.label }</span> }
}

#[test]
fn macro_components_and_text() {
    let el = html! {
        <div class="box" hidden>
            <Widget label="hi" />
            <p>{ "Hello!" }</p>
            <input type="text" name="n" />
            bare text
        </div>
    };
    let out = el.to_string();
    assert!(out.contains(r#"<span class="widget">hi</span>"#), "{out}");
    assert!(out.contains(r#"<p>Hello!</p>"#), "{out}");
    assert!(out.contains(r#"<input type="text" name="n">"#), "{out}");
    assert!(out.contains("hidden"), "{out}");
    assert!(out.contains("bare text"), "{out}");
}

struct Guest {
    entries: Mutex<Vec<(String, String)>>,
}

fn page(
    entries: &[(String, String)],
    name_error: Option<String>,
    name_value: Option<String>,
    message_value: Option<String>,
) -> Element {
    let rows: Vec<Element> = entries
        .iter()
        .map(|(n, m)| html! { <p><strong>{ n.clone() }</strong>: { m.clone() }</p> })
        .collect();
    html! {
        <Layout title="Mini" description="mini test page">
            <Container>
                <Badge label="test" />
                <form method="post" action="/add">
                    <Input name="name" label="Name" error={ name_error } value={ name_value } />
                    <Input name="message" label="Message" value={ message_value } />
                    <Button label="Add" submit=true />
                </form>
                { rows }
            </Container>
        </Layout>
    }
}

fn mini_app() -> App {
    let mut app = App::new().with_state(Guest {
        entries: Mutex::new(Vec::new()),
    });
    app.get("/assets/kakuzu.css", |c: Context| async move {
        c.bytes(default_stylesheet(), "text/css; charset=utf-8")
    });
    app.get("/", |c: Context| async move {
        let state = c.state::<Guest>()?;
        let entries = state.entries.lock().unwrap().clone();
        c.html(page(&entries, None, None, None))
    });
    app.post("/add", |c: Context| async move {
        let state = c.state::<Guest>()?;
        let name = c.form_str("name").unwrap_or("").to_string();
        let message = c.form_str("message").unwrap_or("").to_string();
        if name.trim().is_empty() {
            let entries = state.entries.lock().unwrap().clone();
            return c.status(400).html(page(
                &entries,
                Some("Name is required".to_string()),
                Some(name.clone()),
                Some(message.clone()),
            ));
        }
        state.entries.lock().unwrap().push((name, message));
        c.redirect("/")
    });
    app
}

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
async fn page_renders_with_layout_and_css_route() {
    let addr = spawn(mini_app()).await;

    let res = request(&addr, "GET", "/", b"", &[]).await;
    assert_eq!(res.status, 200);
    assert!(res.header("content-type").unwrap().contains("text/html"));
    assert!(res.body.starts_with("<!DOCTYPE html>"));
    assert!(res.body.contains("<title>Mini</title>"));
    assert!(res.body.contains("kk-badge"));

    let css = request(&addr, "GET", "/assets/kakuzu.css", b"", &[]).await;
    assert_eq!(css.status, 200);
    assert!(css.header("content-type").unwrap().contains("text/css"));
    assert!(css.body.contains(".kk-btn"), "stylesheet missing classes");
    assert!(
        css.body.contains("--kk-accent"),
        "stylesheet missing tokens"
    );
}

#[tokio::test]
async fn form_flow_prg_and_error_rerender() {
    let addr = spawn(mini_app()).await;
    let form = [("Content-Type", "application/x-www-form-urlencoded")];

    let bad = request(&addr, "POST", "/add", b"name=&message=keep+me", &form).await;
    assert_eq!(bad.status, 400);
    assert!(bad.body.contains("Name is required"), "{}", bad.body);
    assert!(
        bad.body.contains("keep me"),
        "message not preserved: {}",
        bad.body
    );

    let good = request(
        &addr,
        "POST",
        "/add",
        b"name=%3Cscript%3Ealert(1)%3C/script%3E&message=hello",
        &form,
    )
    .await;
    assert_eq!(good.status, 302);
    assert_eq!(good.header("location"), Some("/"));

    let home = request(&addr, "GET", "/", b"", &[]).await;
    assert!(
        home.body.contains("&lt;script&gt;"),
        "not escaped: {}",
        home.body
    );
    assert!(!home.body.contains("<script>alert"), "raw script leaked");
    assert!(home.body.contains("hello"));
}
