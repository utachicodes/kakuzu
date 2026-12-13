use kakuzu::prelude::*;

fn main() {
    let mut app = App::new();
    app.get("/", |c: String| async move { c.text("hi") });
}
