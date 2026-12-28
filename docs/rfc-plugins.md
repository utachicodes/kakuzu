# RFC: minimal plugin / integration API

Status: proposed (alpha).  
Scope: a small, low-risk extension point that fits Kakuzu's existing `App` / `Router` / `Middleware` patterns. No async runtime hooks, no dependency injection container, no plugin manager.

## Problem

Kakuzu apps need a repeatable way to package integrations (auth, database clients, metrics, docs, admin panels, feature bundles) without copying setup code into every `main.rs`. The integration point must stay explicit and match the current builder style.

## Goals

- One obvious way to install an integration into an `App`.
- Reuse existing primitives: routes, router mounting, middleware, state, static files, config builders.
- Keep core small: no macros, no background registry, no magic discovery.
- Make failures visible at install/build time (`Result`, not silent partial setup).

## Non-goals (now)

- Async startup/shutdown lifecycle hooks (no lifecycle surface exists in `listen`/`serve` yet).
- Hot reload/unload of plugins.
- A global plugin registry or dynamic loading.
- A database or auth framework inside core.

## API shape

```rust
pub trait Plugin {
    fn install(self, app: &mut App) -> Result<()>;
}

impl App {
    pub fn plugin<P: Plugin>(&mut self, plugin: P) -> Result<&mut Self> {
        plugin.install(self)?;
        Ok(self)
    }
}
```

`Plugin` is implemented for `FnOnce(&mut App) -> Result<()>`, so small one-off integrations do not need a named type.

```rust
use kakuzu::prelude::*;

struct HealthPlugin;

impl Plugin for HealthPlugin {
    fn install(self, app: &mut App) -> Result<()> {
        app.get("/health", |c: Context| async move { c.text("ok") });
        Ok(())
    }
}

let mut app = App::new();
app.plugin(HealthPlugin)?;
app.plugin(|app: &mut App| {
    app.middleware(logger());
    Ok(())
})?;
```

Design notes:

- `self` by value lets a plugin consume its config/builder.
- `&mut App` matches existing mutating registration methods (`middleware`, `route`, route methods).
- `Result<()>` lets a plugin reject invalid config or propagate registration errors.
- Install is synchronous configuration time. Request handling stays in handlers/middleware.

## Lifecycle

Current lifecycle (today):

1. **Configure**: construct `App`, set limits/config, install plugins, register routes/middleware.
2. **Build**: routing tables are built on demand (`built()` / request handling / `serve`).
3. **Serve**: `listen`/`serve` accept connections until ctrl-c/SIGTERM, then drain with a grace period.

Plugin lifecycle (today):

- `install` runs during Configure. It may mutate `App` (routes, middleware, mounted routers). It must not spawn tasks or assume a Tokio runtime unless the caller is already in one.
- There is no `on_start` / `on_stop` hook. Integrations that need startup work (migrations, connection pools, warm caches) do it before `listen`, then pass owned handles through state.

Follow-up when needed (separate RFC/PR, not part of this minimal API):

- An explicit `Lifecycle` hook surface around `serve` (`start(ctx) -> Result<State>, shutdown(state)`), only if real integrations require it.
- A typed state composition story for multiple plugins (see Config/State).

## Integration points

### Middleware

Use `app.middleware(...)` for cross-cutting behavior (logging, CORS, auth gates, request IDs, rate limits). Middleware keeps the existing Hono-style onion model.

```rust
impl Plugin for RequestIdPlugin {
    fn install(self, app: &mut App) -> Result<()> {
        app.middleware(|c: Context, next: kakuzu::Next| async move {
            let res = next.run(c).await?;
            res.header("x-request-id", "...")
        });
        Ok(())
    }
}
```

### Routes

Use `app.get/post/...` for direct routes, or build a `Router` and mount it with `app.route(prefix, router)` for a packaged route set.

```rust
pub fn admin_router() -> Router {
    Router::new().get("/status", |c: Context| async move { c.text("ok") })
}

impl Plugin for AdminPlugin {
    fn install(self, app: &mut App) -> Result<()> {
        app.route("/admin", admin_router());
        Ok(())
    }
}
```

### Static files / assets

Use the existing `static_files(...)` middleware for on-disk assets. For embedded assets, a plugin can register explicit routes that return bytes with a content type.

```rust
impl Plugin for DocsPlugin {
    fn install(self, app: &mut App) -> Result<()> {
        app.middleware(static_files("/docs", "./docs/public"));
        app.get("/docs.css", |c: Context| async move {
            c.bytes(DOCS_CSS, "text/css; charset=utf-8")
        });
        Ok(())
    }
}
```

### Config

Plugins should be plain Rust structs with explicit fields/builders. No stringly-typed config map in core.

```rust
pub struct CorsPlugin {
    pub origin: String,
}

impl Plugin for CorsPlugin {
    fn install(self, app: &mut App) -> Result<()> {
        app.middleware(cors().allow_origin(self.origin));
        Ok(())
    }
}
```

App-wide limits/timeouts remain on `App` builder methods (`body_limit`, `read_timeout`, etc.) because they are server configuration, not feature plugins.

### State

`App::with_state(T)` stores one typed state value, read with `c.state::<T>()?`. This is enough for a single app-owned state object.

Integration point for plugins:

- App owns a concrete `AppState` struct containing db pools, clients, and config.
- Plugins that need handles receive them as constructor fields (preferred), or read from `AppState` in handlers/middleware.
- A plugin may also construct its own handle during install and store it by registering middleware that injects data through request extensions in a follow-up design; request extensions are not part of this minimal RFC.

Known limitation: `with_state` is by-value (`App -> App`), so it is awkward to call from `&mut App` inside `install`. A small follow-up (if needed) is `App::set_state(&mut self, T) -> &mut Self`; not required for this RFC.

### Hosting

Hosting is controlled by `App::listen`/`App::serve`. Plugins do not wrap the server. A hosting integration (reverse-proxy headers, health checks, metrics endpoint) is expressed as middleware/routes/config installed before serve.

### Auth

Auth is not built into core. An auth integration is a plugin that:

- installs middleware to read/verify credentials (cookies, headers, sessions);
- mounts routes for login/logout/callback if needed;
- exposes typed user data via app state or a future request-extension mechanism.

The minimal API supports the first two today. A request-scoped typed extension API would make auth ergonomics better; that is a follow-up.

### Database

Database is not built into core. A DB integration should:

- construct a pool/client outside the plugin when startup I/O is needed;
- pass the handle into the plugin or app state;
- optionally mount health/debug routes behind explicit config.

```rust
struct DbPlugin {
    pool: PgPool, // app-owned handle type
}

impl Plugin for DbPlugin {
    fn install(self, app: &mut App) -> Result<()> {
        let pool = self.pool.clone();
        app.get("/ready", move |c: Context| {
            let pool = pool.clone();
            async move {
                pool.ping().await.map_err(Error::internal)?;
                c.text("ready")
            }
        });
        Ok(())
    }
}
```

(Shape only; Kakuzu core does not depend on any database crate.)

## Compatibility / safety

- No `unsafe`.
- No new dependencies.
- No change to routing, middleware, or handler semantics.
- Plugin install order is explicit; middleware order keeps the existing "first registered is outermost" rule.

## Open questions

1. Should we add `App::set_state(&mut self, T) -> &mut Self` for plugin-friendly state installation?
2. Do we need request extensions (`c.set<T>()` / `c.get::<T>()`) so auth/db plugins can attach per-request data without a single monolithic app state?
3. When real integrations need startup/shutdown work, should lifecycle be a separate trait (`Lifecycle`) or an optional method on `Plugin`?
4. Should `Router` also get `plugin()` for symmetry, or stay explicit?
