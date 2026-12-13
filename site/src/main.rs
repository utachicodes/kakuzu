use kakuzu::Result;

#[tokio::main]
async fn main() -> Result<()> {
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000);
    println!("Kakuzu site on http://0.0.0.0:{port}");
    kakuzu_site::app().listen(port).await
}
