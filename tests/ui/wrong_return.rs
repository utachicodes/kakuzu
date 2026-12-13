use kakuzu::prelude::*;

fn main() {
    let mut app = App::new();
    app.get("/", |_c: Context| async move { "hi" });
}
