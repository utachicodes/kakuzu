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

async fn request_with_headers(
    addr: &str,
    method: &str,
    path: &str,
    body: &str,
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
    stream.write_all(body.as_bytes()).await.unwrap();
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
async fn session_cookie_round_trip_and_clear() {
    let session = SessionCookie::new("sid")
        .secure(false)
        .same_site(SameSite::Lax);
    let login_session = session.clone();
    let me_session = session.clone();
    let logout_session = session.clone();

    let mut app = App::new();
    app.post("/login", move |c: Context| {
        let login_session = login_session.clone();
        async move { c.text("ok").cookie(login_session.make("session-123")) }
    });
    app.get("/me", move |c: Context| {
        let me_session = me_session.clone();
        async move {
            let id = me_session.require(&c)?;
            c.text(format!("hello {id}"))
        }
    });
    app.post("/logout", move |c: Context| {
        let logout_session = logout_session.clone();
        async move { c.text("bye").cookie(logout_session.clear()) }
    });

    let addr = spawn(app).await;

    let login = request_with_headers(&addr, "POST", "/login", "", &[]).await;
    assert_eq!(login.status, 200);
    let set_cookie = login.header("set-cookie").unwrap().to_string();
    assert!(set_cookie.contains("sid=session-123"), "{set_cookie}");
    assert!(set_cookie.contains("HttpOnly"), "{set_cookie}");
    assert!(set_cookie.contains("SameSite=Lax"), "{set_cookie}");

    let me = request_with_headers(&addr, "GET", "/me", "", &[("Cookie", "sid=session-123")]).await;
    assert_eq!(me.status, 200);
    assert_eq!(me.body, "hello session-123");

    let missing = request_with_headers(&addr, "GET", "/me", "", &[]).await;
    assert_eq!(missing.status, 401);

    let logout = request_with_headers(&addr, "POST", "/logout", "", &[]).await;
    let cleared = logout.header("set-cookie").unwrap().to_string();
    assert!(cleared.contains("Max-Age=0"), "{cleared}");
}

#[tokio::test]
async fn csrf_form_post_verification() {
    let csrf = CsrfConfig::new();
    let csrf_for_form = csrf.clone();
    let csrf_for_post = csrf.clone();

    let mut app = App::new();
    app.get("/form", move |c: Context| {
        let csrf_for_form = csrf_for_form.clone();
        async move {
            c.html(format!(
                "<form method='post'><input name='{}' value='tok'></form>",
                csrf_for_form.field_name()
            ))
            .cookie(csrf_for_form.token_cookie("tok"))
        }
    });
    app.post("/submit", move |c: Context| {
        let csrf_for_post = csrf_for_post.clone();
        async move {
            csrf_for_post.verify(&c)?;
            c.text("ok")
        }
    });

    let addr = spawn(app).await;
    let form = request_with_headers(&addr, "GET", "/form", "", &[]).await;
    assert!(
        form.header("set-cookie")
            .unwrap()
            .contains("kakuzu.csrf=tok")
    );

    let ok = request_with_headers(
        &addr,
        "POST",
        "/submit",
        "csrf_token=tok&name=ada",
        &[
            ("Cookie", "kakuzu.csrf=tok"),
            ("Content-Type", "application/x-www-form-urlencoded"),
        ],
    )
    .await;
    assert_eq!(ok.status, 200);
    assert_eq!(ok.body, "ok");

    let bad = request_with_headers(
        &addr,
        "POST",
        "/submit",
        "csrf_token=wrong&name=ada",
        &[
            ("Cookie", "kakuzu.csrf=tok"),
            ("Content-Type", "application/x-www-form-urlencoded"),
        ],
    )
    .await;
    assert_eq!(bad.status, 403);
    assert!(bad.body.contains("invalid csrf token"));

    let missing = request_with_headers(
        &addr,
        "POST",
        "/submit",
        "name=ada",
        &[("Content-Type", "application/x-www-form-urlencoded")],
    )
    .await;
    assert_eq!(missing.status, 403);
}

#[tokio::test]
async fn require_session_middleware_blocks_missing_cookie() {
    let session = SessionCookie::new("sid");
    let mut app = App::new();
    app.middleware(require_session(session.clone()));
    app.get("/private", |c: Context| async move { c.text("secret") });

    let addr = spawn(app).await;
    let blocked = request_with_headers(&addr, "GET", "/private", "", &[]).await;
    assert_eq!(blocked.status, 401);

    let allowed = request_with_headers(&addr, "GET", "/private", "", &[("Cookie", "sid=ok")]).await;
    assert_eq!(allowed.status, 200);
    assert_eq!(allowed.body, "secret");
}
