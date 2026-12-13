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

/// The islands runtime script. Serve it (for example at
/// `/assets/kakuzu-islands.js`) and include it with
/// `<script src="/assets/kakuzu-islands.js" defer></script>` only on
/// pages that use islands such as [`Counter`](crate::Counter).
/// See `docs/islands-spike.md` for why islands are JS-first.
pub fn islands_script() -> &'static str {
    include_str!("islands.js")
}
