#![cfg(feature = "tower-compat")]

use std::time::Duration;

use kakuzu::prelude::*;
use tower::{ServiceBuilder, ServiceExt};

fn request() -> http::Request<http_body_util::Full<bytes::Bytes>> {
    http::Request::builder()
        .uri("/")
        .body(http_body_util::Full::new(bytes::Bytes::new()))
        .unwrap()
}

#[tokio::test]
async fn app_as_tower_service_oneshot() {
    let mut app = App::new();
    app.get("/", |c: Context| async move { c.text("hi") });
    let svc = app.into_tower_service().unwrap();
    let res = svc.oneshot(request()).await.unwrap();
    assert_eq!(res.status().as_u16(), 200);
}

#[tokio::test]
async fn tower_layer_wraps_app() {
    let mut app = App::new();
    app.get("/", |c: Context| async move { c.text("hi") });
    let svc = ServiceBuilder::new()
        .timeout(Duration::from_secs(5))
        .service(app.into_tower_service().unwrap());
    let res = svc.oneshot(request()).await.unwrap();
    assert_eq!(res.status().as_u16(), 200);
}
