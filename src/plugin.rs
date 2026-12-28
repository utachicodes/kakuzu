use crate::app::App;
use crate::error::Result;

/// An installable extension for an [`App`].
///
/// A plugin is configuration-time code: it registers routes, middleware,
/// state, or other app settings when it is installed. It does not run
/// requests and it does not own a runtime.
///
/// ```rust
/// use kakuzu::prelude::*;
///
/// struct Greeting;
///
/// impl Plugin for Greeting {
///     fn install(self, app: &mut App) -> Result<()> {
///         app.get("/hello", |c: Context| async move { c.text("hello") });
///         Ok(())
///     }
/// }
///
/// let mut app = App::new();
/// app.plugin(Greeting).unwrap();
/// ```
///
/// A closure that takes `&mut App` also implements `Plugin`, for small
/// one-off integrations:
///
/// ```rust
/// use kakuzu::prelude::*;
///
/// let mut app = App::new();
/// app.plugin(|app: &mut App| {
///     app.get("/health", |c: Context| async move { c.text("ok") });
///     Ok(())
/// })
/// .unwrap();
/// ```
pub trait Plugin {
    /// Install this plugin into `app`.
    fn install(self, app: &mut App) -> Result<()>;
}

impl<F> Plugin for F
where
    F: FnOnce(&mut App) -> Result<()>,
{
    fn install(self, app: &mut App) -> Result<()> {
        self(app)
    }
}
