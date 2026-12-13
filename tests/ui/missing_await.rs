use kakuzu::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct NewUser {
    #[allow(dead_code)]
    name: String,
}

fn main() {
    let mut app = App::new();
    app.post("/users", |c: Context| async move {
        let user: NewUser = c.body_json()?;
        let _ = user.name;
        c.text("ok")
    });
}
