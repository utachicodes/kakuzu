use kakuzu::prelude::*;

struct HealthPlugin;

impl Plugin for HealthPlugin {
    fn install(self, app: &mut App) -> Result<()> {
        app.get("/health", |c: Context| async move { c.text("ok") });
        Ok(())
    }
}

struct PrefixPlugin {
    prefix: &'static str,
}

impl Plugin for PrefixPlugin {
    fn install(self, app: &mut App) -> Result<()> {
        let path = format!("{}/ping", self.prefix);
        app.get(&path, |c: Context| async move { c.text("pong") });
        Ok(())
    }
}

#[tokio::test]
async fn plugin_installs_routes() {
    let mut app = App::new();
    app.plugin(HealthPlugin).unwrap();

    let res = app.request("/health").await;
    assert_eq!(res.status().as_u16(), 200);
    assert_eq!(res.text(), "ok");
}

#[tokio::test]
async fn plugin_can_register_middleware_and_routes() {
    let mut app = App::new();
    app.plugin(|app: &mut App| {
        app.middleware(|c: Context, next: kakuzu::Next| async move {
            let mut res = next.run(c).await?;
            res = res.header("x-plugin", "on");
            Ok::<_, Error>(res)
        });
        app.get("/from-closure", |c: Context| async move { c.text("yes") });
        Ok(())
    })
    .unwrap();

    let res = app.request("/from-closure").await;
    assert_eq!(res.status().as_u16(), 200);
    assert_eq!(res.text(), "yes");
    assert_eq!(res.header("x-plugin").unwrap(), "on");
}

#[tokio::test]
async fn plugin_errors_are_returned() {
    let mut app = App::new();
    let err = match app
        .plugin(|_app: &mut App| -> Result<()> { Err(Error::internal("bad plugin config")) })
    {
        Ok(_) => panic!("expected plugin install to fail"),
        Err(err) => err,
    };
    assert_eq!(err.status().as_u16(), 500);
    assert!(err.message().contains("bad plugin config"));
}

#[tokio::test]
async fn multiple_plugins_compose() {
    let mut app = App::new();
    app.plugin(HealthPlugin).unwrap();
    app.plugin(PrefixPlugin { prefix: "/v1" }).unwrap();

    let health = app.request("/health").await;
    assert_eq!(health.text(), "ok");

    let ping = app.request("/v1/ping").await;
    assert_eq!(ping.text(), "pong");
}
