use kakuzu::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
struct NewUser {
    name: String,
}

#[derive(Debug, Serialize)]
struct CreatedUser {
    id: u32,
    name: String,
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = App::new();

    app.get("/", |c: Context| async move { c.text("Hello!") });

    app.get("/users/:id", |c: Context| async move {
        let id: u32 = c.param("id")?;
        c.json(json!({ "id": id }))
    });

    app.post("/users", |c: Context| async move {
        let user: NewUser = c.body_json().await?;
        c.status(201).json(CreatedUser {
            id: 1,
            name: user.name,
        })
    });

    let api = Router::new().get("/health", |c: Context| async move { c.text("ok") });
    app.route("/api", api);

    app.listen(3000).await
}
