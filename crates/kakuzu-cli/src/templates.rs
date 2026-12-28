//! Project templates for `kakuzu new`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Template {
    Api,
    Fullstack,
}

pub fn cargo_toml(name: &str) -> String {
    format!(
        r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2024"

[dependencies]
# Kakuzu is not on crates.io yet, so the template uses the git main
# branch. Switch to a version constraint once it is published.
kakuzu = {{ git = "https://github.com/utachicodes/kakuzu", branch = "main" }}
tokio = {{ version = "1", features = ["rt-multi-thread", "macros"] }}
serde = {{ version = "1", features = ["derive"] }}
"#
    )
}

pub fn readme(name: &str, template: Template) -> String {
    let kind = match template {
        Template::Api => "a JSON API",
        Template::Fullstack => "a fullstack app (pages, components, forms, and an API)",
    };
    format!(
        "# {name}\n\nA Kakuzu app: {kind}, in one Rust binary.\n\n## Run\n\n```sh\ncargo run\n```\n\nListens on `$PORT` (default 3000).\n\n## Dev loop\n\nWith the Kakuzu CLI installed (`kakuzu --version`):\n\n```sh\nkakuzu dev\n```\n\nRebuilds and restarts on file changes.\n\n## Build\n\n```sh\nkakuzu build\n./dist/{name}\n```\n"
    )
}

pub const GITIGNORE: &str = "/target\n/dist\n";

pub const API_MAIN: &str = r##"use kakuzu::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct NewUser {
    name: String,
}

fn port() -> u16 {
    std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000)
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = App::new();

    app.middleware(logger());
    app.middleware(cors());

    app.get("/", |c: Context| async move { c.text("Hello!") });

    app.get("/users/:id", |c: Context| async move {
        let id: u32 = c.param("id")?;
        c.json(json!({ "id": id }))
    });

    app.post("/users", |c: Context| async move {
        let user: NewUser = c.body_json().await?;
        c.status(201).json(json!({ "id": 1, "name": user.name }))
    });

    app.listen(port()).await
}
"##;

pub const FULLSTACK_MAIN: &str = r##"use std::sync::Mutex;

use kakuzu::prelude::*;

struct Guestbook {
    entries: Mutex<Vec<String>>,
}

fn page(entries: &[String]) -> Element {
    let rows: Vec<Element> = entries
        .iter()
        .map(|entry| html! { <p>{ entry.clone() }</p> })
        .collect();
    html! {
        <Layout title="My app" description="A fullstack Kakuzu app">
            <Container>
                <Nav brand="My app" brand_href="/" />
                <h1>{ "Welcome" }</h1>
                <form method="post" action="/add">
                    <Input name="entry" label="Say something" required=true />
                    <Button label="Add" submit=true />
                </form>
                { rows }
            </Container>
        </Layout>
    }
}

fn port() -> u16 {
    std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000)
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = App::new().with_state(Guestbook {
        entries: Mutex::new(Vec::new()),
    });

    app.middleware(logger());

    app.get("/assets/kakuzu.css", |c: Context| async move {
        c.bytes(default_stylesheet(), "text/css; charset=utf-8")
    });

    app.get("/", |c: Context| async move {
        let state = c.state::<Guestbook>()?;
        c.html(page(&state.entries.lock().unwrap()))
    });

    app.post("/add", |c: Context| async move {
        let state = c.state::<Guestbook>()?;
        let entry = c.form_str("entry")?.to_string();
        state.entries.lock().unwrap().push(entry);
        c.redirect("/")
    });

    app.listen(port()).await
}
"##;
