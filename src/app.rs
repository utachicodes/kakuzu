use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use http::Method;

use crate::error::{Error, Result};
use crate::handler::{
    BoxedHandler, BoxedMiddleware, Handler, Middleware, box_handler, box_middleware,
};
use crate::routing::{join_prefix, translate};

pub(crate) struct RouteEntry {
    pub method: Method,
    pub user_pattern: String,
    pub handler: Arc<BoxedHandler>,
    /// Middleware local to this route (from its Router), in order.
    pub local_middlewares: Vec<Arc<BoxedMiddleware>>,
}

pub(crate) struct BuiltRoute {
    pub user_pattern: String,
    pub handler: Arc<BoxedHandler>,
    /// Full chain: app middleware first (outermost), then route-local.
    pub chain: Arc<Vec<Arc<BoxedMiddleware>>>,
    pub bare_wildcard: bool,
}

/// Network-server limits, set with the `App` builder methods.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ServerLimits {
    /// Max time to receive a request head (also bounds an idle keep-alive wait).
    pub header_read_timeout: Duration,
    /// Max time to receive a whole request body.
    pub read_timeout: Duration,
    /// Max simultaneously open connections.
    pub max_connections: usize,
}

impl Default for ServerLimits {
    fn default() -> Self {
        Self {
            header_read_timeout: Duration::from_secs(30),
            read_timeout: Duration::from_secs(30),
            max_connections: 10_000,
        }
    }
}

pub(crate) struct Built {
    pub by_method: HashMap<Method, matchit::Router<usize>>,
    pub routes: Vec<BuiltRoute>,
    pub app_chain: Arc<Vec<Arc<BoxedMiddleware>>>,
    pub state: Option<Arc<dyn Any + Send + Sync>>,
    pub body_limit: usize,
    pub limits: ServerLimits,
}

/// The application. Configure it, then call `listen()`.
///
/// ```rust
/// use kakuzu::prelude::*;
///
/// # fn configure() {
/// let mut app = App::new();
/// app.get("/", |c: Context| async move { c.text("Hello!") });
/// app.get("/users/:id", |c: Context| async move {
///     let id: u32 = c.param("id")?;
///     c.json(json!({ "id": id }))
/// });
/// # }
/// ```
pub struct App {
    pub(crate) routes: Vec<RouteEntry>,
    pub(crate) middlewares: Vec<Arc<BoxedMiddleware>>,
    pub(crate) state: Option<Arc<dyn Any + Send + Sync>>,
    pub(crate) body_limit: usize,
    pub(crate) limits: ServerLimits,
    built: Option<Arc<Built>>,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    /// A new, empty app. Body limit defaults to 1 MiB.
    pub fn new() -> Self {
        Self {
            routes: Vec::new(),
            middlewares: Vec::new(),
            state: None,
            body_limit: 1024 * 1024,
            limits: ServerLimits::default(),
            built: None,
        }
    }

    /// Set the shared state, readable in handlers with `c.state::<T>()?`.
    pub fn with_state<T: Any + Send + Sync + 'static>(mut self, state: T) -> Self {
        self.state = Some(Arc::new(Arc::new(state)) as Arc<dyn Any + Send + Sync>);
        self.built = None;
        self
    }

    /// Set the maximum request body size in bytes. Over the limit is a 413.
    pub fn body_limit(mut self, limit: usize) -> Self {
        self.body_limit = limit;
        self.built = None;
        self
    }

    /// Set how long a client may take to send a request head
    /// (request line and headers). It also bounds how long an idle
    /// keep-alive connection is kept open. Default 30 seconds. A client
    /// that is slower is disconnected, so one stalled socket cannot hold
    /// a connection forever. Applies to `listen`/`serve` only.
    pub fn header_read_timeout(mut self, timeout: Duration) -> Self {
        self.limits.header_read_timeout = timeout;
        self.built = None;
        self
    }

    /// Set how long a client may take to send a whole request body.
    /// Default 30 seconds; a slower client gets a 408. This is a
    /// deadline on the body as a whole, so it also stops a client that
    /// trickles bytes. Applies to `listen`/`serve` only.
    pub fn read_timeout(mut self, timeout: Duration) -> Self {
        self.limits.read_timeout = timeout;
        self.built = None;
        self
    }

    /// Set the maximum number of open connections. While the cap is
    /// reached, new connections wait in the OS accept queue until one
    /// closes. Default 10,000; `0` is treated as `1`. Applies to
    /// `listen`/`serve` only.
    pub fn max_connections(mut self, max: usize) -> Self {
        self.limits.max_connections = max.max(1);
        self.built = None;
        self
    }

    fn invalidate(&mut self) {
        self.built = None;
    }

    /// Add middleware. First registered is outermost.
    pub fn middleware<M: Middleware>(&mut self, mw: M) -> &mut Self {
        self.middlewares.push(box_middleware(mw));
        self.invalidate();
        self
    }

    /// Install a plugin.
    ///
    /// A plugin registers routes, middleware, or state at configuration time.
    /// See [`Plugin`](crate::Plugin).
    pub fn plugin<P: crate::plugin::Plugin>(&mut self, plugin: P) -> Result<&mut Self> {
        plugin.install(self)?;
        Ok(self)
    }

    /// Mount a Router under a prefix, e.g. `app.route("/api", api)`.
    pub fn route(&mut self, prefix: &str, router: Router) -> &mut Self {
        for mut entry in router.into_prefixed(prefix) {
            // Router middleware was prepended in into_prefixed? No: it is
            // stored on each entry at Router::middleware call sites via
            // snapshot at mount time in Router::into_prefixed.
            entry.user_pattern = join_prefix(prefix, &entry.user_pattern);
            self.routes.push(entry);
        }
        self.invalidate();
        self
    }

    pub(crate) fn add_route<H: Handler>(
        &mut self,
        method: Method,
        pattern: &str,
        handler: H,
    ) -> &mut Self {
        // Validate translatability now so a typo fails at startup
        // registration, with the pattern in the message.
        if let Err(e) = translate(pattern) {
            panic!("invalid route pattern: {e}");
        }
        self.routes.push(RouteEntry {
            method,
            user_pattern: pattern.to_string(),
            handler: box_handler(handler),
            local_middlewares: Vec::new(),
        });
        self.invalidate();
        self
    }

    /// Register a GET route. Also answers HEAD.
    pub fn get<H: Handler>(&mut self, pattern: &str, handler: H) -> &mut Self {
        self.add_route(Method::GET, pattern, handler)
    }

    /// Register a POST route.
    pub fn post<H: Handler>(&mut self, pattern: &str, handler: H) -> &mut Self {
        self.add_route(Method::POST, pattern, handler)
    }

    /// Register a PUT route.
    pub fn put<H: Handler>(&mut self, pattern: &str, handler: H) -> &mut Self {
        self.add_route(Method::PUT, pattern, handler)
    }

    /// Register a PATCH route.
    pub fn patch<H: Handler>(&mut self, pattern: &str, handler: H) -> &mut Self {
        self.add_route(Method::PATCH, pattern, handler)
    }

    /// Register a DELETE route.
    pub fn delete<H: Handler>(&mut self, pattern: &str, handler: H) -> &mut Self {
        self.add_route(Method::DELETE, pattern, handler)
    }

    /// Register a HEAD route.
    pub fn head<H: Handler>(&mut self, pattern: &str, handler: H) -> &mut Self {
        self.add_route(Method::HEAD, pattern, handler)
    }

    /// Register an OPTIONS route.
    pub fn options<H: Handler>(&mut self, pattern: &str, handler: H) -> &mut Self {
        self.add_route(Method::OPTIONS, pattern, handler)
    }

    pub(crate) fn built(&mut self) -> Result<Arc<Built>> {
        if let Some(b) = &self.built {
            return Ok(b.clone());
        }
        let built = build_built(
            &self.routes,
            &self.middlewares,
            self.state.clone(),
            self.body_limit,
            self.limits,
        )?;
        self.built = Some(built.clone());
        Ok(built)
    }

    /// Build (or rebuild) the routing tables without running.
    /// Used by the Phase 5 test client through a foreground clone trick:
    /// it takes `&self` by building from a temporary copy of the tables.
    #[allow(dead_code)] // used by the Phase 5 test client
    pub(crate) fn built_arc(&self) -> Result<Arc<Built>> {
        build_built(
            &self.routes,
            &self.middlewares,
            self.state.clone(),
            self.body_limit,
            self.limits,
        )
    }
}

fn build_built(
    routes: &[RouteEntry],
    app_middlewares: &[Arc<BoxedMiddleware>],
    state: Option<Arc<dyn Any + Send + Sync>>,
    body_limit: usize,
    limits: ServerLimits,
) -> Result<Arc<Built>> {
    // Last registration wins for (method, user pattern): dedupe keeping
    // the final entry, preserving first-seen order otherwise.
    let mut deduped: Vec<&RouteEntry> = Vec::new();
    for route in routes {
        if let Some(slot) = deduped
            .iter_mut()
            .find(|r| r.method == route.method && r.user_pattern == route.user_pattern)
        {
            *slot = route;
        } else {
            deduped.push(route);
        }
    }

    let app_chain: Arc<Vec<Arc<BoxedMiddleware>>> = Arc::new(app_middlewares.to_vec());
    let mut by_method: HashMap<Method, matchit::Router<usize>> = HashMap::new();
    let mut built_routes: Vec<BuiltRoute> = Vec::with_capacity(deduped.len());

    for route in &deduped {
        let translated = translate(&route.user_pattern)
            .map_err(|e| Error::internal(format!("invalid route '{}': {e}", route.user_pattern)))?;
        let id = built_routes.len();
        let mut chain: Vec<Arc<BoxedMiddleware>> = app_middlewares.to_vec();
        chain.extend(route.local_middlewares.iter().cloned());
        built_routes.push(BuiltRoute {
            user_pattern: route.user_pattern.clone(),
            handler: route.handler.clone(),
            chain: Arc::new(chain),
            bare_wildcard: translated.bare_wildcard,
        });
        let methods: &[Method] = if route.method == Method::GET {
            &[Method::GET, Method::HEAD]
        } else {
            std::slice::from_ref(&route.method)
        };
        for method in methods {
            let router = by_method.entry(method.clone()).or_default();
            router.insert(translated.pattern.clone(), id).map_err(|e| {
                Error::internal(format!(
                    "invalid route '{}' ({}): {e}",
                    route.user_pattern, route.method
                ))
            })?;
        }
    }

    Ok(Arc::new(Built {
        by_method,
        routes: built_routes,
        app_chain,
        state,
        body_limit,
        limits,
    }))
}

/// A bundle of routes mountable on an [`App`], or on another Router.
///
/// ```rust
/// use kakuzu::prelude::*;
///
/// let api = Router::new().get("/health", |c: Context| async move { c.text("ok") });
/// let mut app = App::new();
/// app.route("/api", api);
/// ```
pub struct Router {
    pub(crate) routes: Vec<RouteEntry>,
    pub(crate) middlewares: Vec<Arc<BoxedMiddleware>>,
}

impl Default for Router {
    fn default() -> Self {
        Self::new()
    }
}

impl Router {
    /// An empty router.
    pub fn new() -> Self {
        Self {
            routes: Vec::new(),
            middlewares: Vec::new(),
        }
    }

    /// Add router-local middleware. It applies to routes registered
    /// on this router, inside the app middleware.
    pub fn middleware<M: Middleware>(mut self, mw: M) -> Self {
        self.middlewares.push(box_middleware(mw));
        self
    }

    fn add<H: Handler>(mut self, method: Method, pattern: &str, handler: H) -> Self {
        if let Err(e) = translate(pattern) {
            panic!("invalid route pattern: {e}");
        }
        self.routes.push(RouteEntry {
            method,
            user_pattern: pattern.to_string(),
            handler: box_handler(handler),
            local_middlewares: Vec::new(),
        });
        self
    }

    /// Register a GET route. Also answers HEAD.
    pub fn get<H: Handler>(self, pattern: &str, handler: H) -> Self {
        self.add(Method::GET, pattern, handler)
    }

    /// Register a POST route.
    pub fn post<H: Handler>(self, pattern: &str, handler: H) -> Self {
        self.add(Method::POST, pattern, handler)
    }

    /// Register a PUT route.
    pub fn put<H: Handler>(self, pattern: &str, handler: H) -> Self {
        self.add(Method::PUT, pattern, handler)
    }

    /// Register a PATCH route.
    pub fn patch<H: Handler>(self, pattern: &str, handler: H) -> Self {
        self.add(Method::PATCH, pattern, handler)
    }

    /// Register a DELETE route.
    pub fn delete<H: Handler>(self, pattern: &str, handler: H) -> Self {
        self.add(Method::DELETE, pattern, handler)
    }

    /// Register a HEAD route.
    pub fn head<H: Handler>(self, pattern: &str, handler: H) -> Self {
        self.add(Method::HEAD, pattern, handler)
    }

    /// Register an OPTIONS route.
    pub fn options<H: Handler>(self, pattern: &str, handler: H) -> Self {
        self.add(Method::OPTIONS, pattern, handler)
    }

    /// Mount another Router under a prefix.
    pub fn route(mut self, prefix: &str, other: Router) -> Self {
        let mut entries = other.into_prefixed(prefix);
        for e in &mut entries {
            e.user_pattern = join_prefix(prefix, &e.user_pattern);
        }
        self.routes.extend(entries);
        self
    }

    /// Flatten with this router's middleware attached to each route.
    /// The caller applies the mount prefix to `user_pattern`.
    fn into_prefixed(self, _prefix: &str) -> Vec<RouteEntry> {
        let local = self.middlewares.clone();
        self.routes
            .into_iter()
            .map(|mut r| {
                let mut all = local.clone();
                all.extend(r.local_middlewares.iter().cloned());
                r.local_middlewares = all;
                r
            })
            .collect()
    }
}
