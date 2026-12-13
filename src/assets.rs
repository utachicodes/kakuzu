/// The default stylesheet served at `/assets/kakuzu.css` in examples.
///
/// Serve it with a route like:
///
/// ```rust,no_run
/// use kakuzu::prelude::*;
/// # fn app() {
/// let mut app = App::new();
/// app.get("/assets/kakuzu.css", |c: Context| async move {
///     c.bytes(kakuzu::default_stylesheet(), "text/css; charset=utf-8")
/// });
/// # }
/// ```
pub fn default_stylesheet() -> &'static str {
    include_str!("kakuzu.css")
}
