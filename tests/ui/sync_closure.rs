use kakuzu::prelude::*;

fn main() {
    let mut app = App::new();
    app.get("/", |c: Context| c.text("hi"));
}
