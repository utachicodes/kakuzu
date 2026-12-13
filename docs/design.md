# Phase 0 design

Kakuzu is a fullstack Rust web framework for developers coming from Hono, Express, Deno, Bun, or Next.js. The goal: a JavaScript developer reads a Kakuzu app and understands it in minutes, gets APIs, pages, and components in one codebase, and deploys a single static binary.

This document covers the public API, the core types, how handlers are stored and called, the error model, and the main risks. No code is written in this phase.

## Decisions to confirm in review

1. Crate name and binary name: `kakuzu`.
2. License: MIT for now, confirmed before the first crates.io release.
3. MSRV: pick the lowest stable version that supports edition 2024, and test it in CI.
4. State: `c.state::<T>()?` returns `Result<Arc<T>, Error>`, not a reference. Rationale below.
5. Fullstack scope: pages and components are core (Phase 3), not an add-on. Server rendering is the default. Browser interactivity is opt-in client islands (Phase 5), decided by a spike before any code is committed to that approach.
6. Page routes: explicit registration in `main.rs` (like the API routes), not Next.js-style file routing, until the CLI can generate the registration (open question below).

## Public API

```rust
use kakuzu::prelude::*;

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = App::new();

    app.middleware(logger());
    app.middleware(cors());

    app.get("/", |c: Context| async move { c.text("Hello!") });

    app.get("/users/:id", |c: Context| async move {
        let id: u32 = c.param("id")?;
        c.json(json!({ "id": id }))
    });

    app.post("/users", |c: Context| async move {
        let user: NewUser = c.body_json().await?;
        c.status(201).json(user)
    });

    let api = Router::new().get("/health", |c: Context| async move { c.text("ok") });
    app.route("/api", api);

    app.listen(3000).await
}
```

Method helpers on `App` and `Router`: `get`, `post`, `put`, `patch`, `delete`, `head`, `options`. `App` also has `route(prefix, router)` for mounting a `Router`, and `listen(port)` plus `serve(listener)` for running.

Middleware follows the Hono onion model:

```rust
app.middleware(|c: Context, next: Next| async move {
    let start = Instant::now();
    let res = next.run(c).await;
    println!("took {:?}", start.elapsed());
    res
});
```

The first middleware registered is the outermost layer.

## Fullstack scope

Kakuzu replaces a Next.js shaped workflow: pages, components, a shared layout, forms, and API routes in one project, deployed as one binary. The API in the previous section is the backend half. This section is the frontend half.

### Components

A component is a Rust function returning an `Element`. Authors write markup with an `html!` macro, chosen because JSX-like syntax is what Next.js and React developers already read. Alternatives considered: string building (error prone, no escaping discipline) and builder calls like `div().class("x").child(...)` (verbose, ugly in Rust). The macro wins on readability for the target user.

```rust
fn Badge(label: &str) -> Element {
    html! { <span class="kk-badge">{ label }</span> }
}

app.get("/", |c: Context| async move {
    c.html(html! {
        <Layout title="Home">
            <h1>{ "Welcome" }</h1>
            <Badge label="new" />
        </Layout>
    })
});
```

Rules:

- Text and attribute values are escaped by default. Raw HTML requires an explicit `raw(...)` call, so the dangerous choice is visible in review.
- Props are ordinary function arguments or a plain struct. Children are passed as an `Element` argument (or `Vec<Element>` for lists). No trait objects in component signatures.
- Components are sync by default. A page handler stays async and does data loading (`state()` plus a database call), then passes plain data into components. Async components are an open question: they are convenient, but they complicate ordering and error handling. Start sync, revisit if the example app hurts.
- `Element` is a concrete owned tree (tag, attributes, children) that renders to a `String`. It is not a trait, so server rendering, tests (`render_to_string`), and later islands all share one representation.

### Pages, layouts, and metadata

A page is just a route handler returning `c.html(component)`. A `Layout` component wraps pages: it owns the `<html>` shell, `<head>`, the stylesheet link, navigation, and the `children` slot. The Phase 3 built-in `Layout` accepts a `title` and optional description, which fill `<title>` and the meta description tags. Nested layouts compose by wrapping: a page can put its own section layout inside the app layout, which is the Next.js mental model without file-system magic.

### Built-in components and styling

"Beautiful" needs a concrete definition or it means nothing. Phase 3 ships:

- A default stylesheet served as a static asset, with component class names prefixed `kk-` (for example `kk-button`, `kk-card`). No CSS framework is forced on users, and Tailwind or a user's own stylesheet can replace or extend the defaults.
- Design tokens as CSS variables (`--kk-bg`, `--kk-fg`, `--kk-accent`, radius, spacing) at `:root`, plus a `data-theme="dark"` block. Theming means changing variables, not forking components.
- Accessible primitives built on native elements where the platform already does the work: `<button>`, `<input>` with `<label>`, `<dialog>` for modal, `<nav>`, semantic landmarks. Focus styles and color contrast are part of the acceptance criteria, not polish added later.
- Components: `Layout`, `Button`, `Input`, `Textarea`, `Select`, `Checkbox`/`Radio`, `Card`, `Badge`, `Nav`/`NavLink`, `Table` basics, `Alert`, `Container`, and spacing helpers. The gallery in Phase 6 renders every one of them live.

### Forms without JavaScript

A form is a plain HTML `<form method="post">` posting to a Kakuzu route, parsed with `c.body_form()` (Phase 2). The handler validates (Phase 5 helpers), then either redirects on success (Post/Redirect/Get) or re-renders the page with errors shown next to the fields. This works with JavaScript disabled, which is the point: interactivity is layered on later, not required for correctness.

### Interactivity: client islands (Phase 5)

Default pages ship no JavaScript. Interactive components opt in as islands: the server renders the same component, marks it as an island, serializes its props to JSON, and the browser hydrates only those islands. The open decision is how island code is written and built:

- Option A: islands are Rust compiled to WebAssembly by the CLI. Truly one language, but the user needs a Wasm target installed, and bundle size and build time suffer.
- Option B: islands are small generated JavaScript snippets for narrow cases (toggles, dialogs). Fast and simple, but it reinvents pieces of a frontend framework.
- Option C: adopt an existing Rust frontend framework for islands only. Fastest path to real interactivity, at the cost of a large dependency and two mental models.

Recommendation: run a time-boxed spike in Phase 5 and choose with bundle size, dev-loop speed, and build complexity measured, not guessed. Phase 3 must not depend on the answer: server components, forms, and the component API are the same either way.

### Assets

CSS, JavaScript, fonts, and images are static files served by the Phase 2 static-files middleware, with far-future cache headers for fingerprinted files. The CLI (Phase 4) copies project assets into the output next to the binary. The binary stays single-file for code; assets sit beside it. Pretending assets can be embedded cheaply is Phase 4's decision to revisit with `include_bytes!` costs measured.

## Core types

### App

Owns the route table, the middleware chain, and the shared state. Built by mutation (`app.get(...)`, `app.middleware(...)`), then consumed by `listen()` or `serve()`.

State is set once with `App::with_state(state)`. It is stored as `Arc<dyn Any + Send + Sync>` holding an `Arc<T>`, so `Context::state::<T>()` can downcast it. `state()` returns `Result<Arc<T>, Error>`:

- Returning an `Arc` clone, not a reference, means the value can outlive the context, for example when middleware passes the context to `next.run(c)`.
- Returning a `Result` means a missing or mistyped state becomes a 500 response with a clear message, instead of a panic that kills the connection.

### Router

A bundle of routes (and, from Phase 2, its own middleware) that can be mounted on an `App` or another `Router` with `route(prefix, other)`. Mounting prefixes the path patterns at registration time. `Router::new().get(...).post(...)` chains and returns `Self`.

Routing uses `matchit`, one router per HTTP method. Priority is static segment first, then `:param`, then `*wildcard`, which matches what Hono and Express users expect. Unmatched paths return 404. A path matched under a different method returns 405.

### Context

The single request object. It is passed by value into handlers and middleware.

Contents:

- Method, path, and raw query string.
- Path params from the matched route, stored as owned strings.
- Request headers (`http::HeaderMap`).
- Request body bytes, read before the handler runs (see Risks).
- Response headers set so far.
- The shared state handle.

Methods (Phase 1 unless noted):

- `c.param::<T>("id")?` parses a path param as `T: FromStr`. `c.params()` returns the raw map for cases the typed form does not cover.
- `c.query::<T>("page")?` parses a query value as `T: FromStr`. `c.query_str("q")` returns the raw string.
- `c.header("name")` returns an optional request header value.
- `c.set_header("name", "value")` sets a response header. Requires `mut c`. Chaining `.header(...)` on a response does the same job without `mut`, and is the preferred form.
- `c.body_json::<T>().await?` (Phase 2) deserializes the body as JSON. `c.body_text().await?` returns it as text.
- `c.state::<T>()?` returns the shared state (Phase 2).
- Response builders: `c.text(...)`, `c.json(...)`, `c.html(...)`, and `c.status(code)` which returns a small builder with the same three methods. So `c.status(201).json(user)` works.

For experts, `c.request()` exposes the raw parts (method, URI, headers, version) and `c.body_bytes()` exposes the buffered body.

### Response

A plain owned value: status, headers, and a body (`Bytes`). Constructors clone the context's pending response headers in. Builders: `.status(code)`, `.header(name, value)`, `.json(value)`, `.text(value)`, `.html(value)`. `c.redirect(url)` and `c.redirect(url, 302)` build a redirect response.

Serialization failure in `.json(...)` is treated as an internal error at conversion time (see Error model), not a panic.

### Error

One error type for the whole framework. It carries an HTTP status, a message, and an optional source. Constructors: `Error::new(status, message)`, `bad_request(...)`, `not_found(...)`, `internal(...)`, and similar helpers.

Automatic conversion into `Error`:

- `serde_json::Error` from `body_json()`: 400, message from the parser.
- Param and query parse failures: 400, message names the parameter and the bad value.
- Missing path param (code asked for a name the route did not define): 500, message names the param and the route. This is a programming error, not a client error.
- Body larger than the limit: 413.
- Body read or IO failures: 500.

### Element (Phase 3)

The rendered output of a component: an owned tree of nodes. `Element::render(&self) -> String` produces escaped HTML. Helpers: `Element::text(...)` for a bare text node and `raw(...)` as the explicit unescaped escape hatch. `c.html(element)` (and `c.html(string)`) sets `Content-Type: text/html; charset=utf-8`. For tests, components render with `element.to_string()` or a `render` test helper, with no server involved.

### Next

The handle passed to middleware. `next.run(c).await` invokes the rest of the chain and returns `Result<Response, Error>`. `Next` holds the position in the middleware list and the endpoint handler. It is consumed by the call, so each layer runs the rest of the chain at most once.

## How handlers are stored and called

Decision: boxed handlers, not generic handlers.

Each route stores an `Arc<dyn HandlerFn>`, where `HandlerFn` is roughly:

```rust
trait HandlerFn: Send + Sync {
    fn call(&self, c: Context) -> Pin<Box<dyn Future<Output = Result<Response, Error>> + Send>>;
}
```

A blanket impl adapts any closure of the form `Fn(Context) -> Fut` where `Fut` is a future. Registration wraps the closure in an `Arc` closure that boxes the returned future.

Why boxed, not generic (the Axum approach):

- Heterogeneous handlers coexist in one route table. With generics, every route has a different type and combining them needs type gymnastics that leak into user code.
- Compiler errors stay about the handler, not about router trait bounds. A wrong signature produces one error naming the expected shape, reinforced with `#[diagnostic::on_unimplemented]` notes (Phase 1, covered by trybuild tests).
- The cost is one allocation per handler call plus `Arc` clones. Phase 1 ends with a quick benchmark to confirm this stays near the 10 to 15 percent target. If it does not, the fallback is a generic `App` with an explicit conversion at the `listen()` boundary, which keeps user-facing signatures unchanged.

Resolving a spec inconsistency: the target API shows `c.text("Hello!")` returned directly in one handler and `?` used in another, which means handlers return `Response` sometimes and `Result<Response, Error>` other times. Both forms are supported. A small public trait, implemented for `Response` and for `Result<Response, Error>` (and `Result<Response, E>` where `E` converts into `Error`), normalizes the output. Users never write the trait name.

Middleware is stored the same way: `Arc<dyn Fn(Context, Next) -> Pin<Box<dyn Future<Output = Result<Response, Error>> + Send>> + Send + Sync>`.

Consuming self for `listen()`: `app.listen(3000).await` consumes the `App`. This matches the idea that an app is configured, then run. `serve(listener)` is the variant for tests and for binding a specific address. `listen(port)` binds `0.0.0.0` by default; this is documented, and `serve()` is the way to bind `127.0.0.1` only.

## Request flow

1. Hyper accepts the connection (HTTP/1.1 and HTTP/2) and calls the service.
2. The body is read into memory up to a size limit (default 1 MiB, configurable in Phase 2). Over the limit: 413, handler never runs.
3. The path is matched in the per-method `matchit` router. No match: 404 JSON. Path matched under another method: 405 JSON.
4. A `Context` is built from the request parts, the matched params, the body bytes, and the state.
5. The middleware chain runs, ending in the matched handler.
6. The resulting `Result<Response, Error>` is converted to a response. Errors become JSON: `{"error": "message"}` with `Content-Type: application/json`. For 5xx errors the client sees a generic message (`internal server error`). The detail goes to the error's `Debug` output for the server log, since the core crate takes no logging dependency.

Reading the whole body before the handler runs is a deliberate Phase 1 simplification. It makes `body_json()` and `body_text()` trivial and the handler signature stable. Streaming bodies are a Phase 2 addition behind `c.body_stream()`, and handlers that never read the body still pay the read cost until then. This is listed as a risk, not hidden.

Automatic `HEAD` for `GET` routes: yes, `GET` routes also answer `HEAD`, with the body stripped by Hyper. Automatic `OPTIONS`: no, except CORS preflight handled by the CORS middleware in Phase 2.

## Error model

- Handlers and middleware return `Result<Response, Error>` (or a bare `Response`, normalized as described above).
- `?` works anywhere an error converts into `Error` via `From`. `Error` implements `From` for the serde and parse errors listed above.
- `Error` converts into a `Response` for the framework. Users who want custom error bodies can map `Err` to their own response in middleware, or return a `Response` directly.
- The default error body is `{"error": "message"}`. Status defaults: client-caused errors keep their specific 4xx messages. Server errors hide detail from the client.

## Dependencies (core crate)

Each dependency must justify itself. Planned list for Phase 1:

| Crate | Why |
| --- | --- |
| `tokio` | Runtime, TCP listener, signal handling for graceful shutdown |
| `hyper` | HTTP/1.1 and HTTP/2 server |
| `http` | Request and response types Hyper works with |
| `http-body-util` | Body types to bridge Hyper and `Bytes` |
| `bytes` | Body storage |
| `matchit` | Routing: static, `:param`, `*wildcard` |
| `serde`, `serde_json` | JSON bodies and responses |
| `futures-util` (maybe) | Only if needed for future combinators. Prefer `std` futures first |
| `kakuzu-macros` (workspace proc-macro crate, Phase 3) | The `html!` macro. Proc macros add build time, so this stays a separate crate and the core API must be usable without it |

No `async-trait`, no logging crate, and no Tower in the core. `#[tokio::main]` in examples needs Tokio's `macros` and `rt-multi-thread` features, which are enabled by the example's own dev-dependencies setup, not forced on users.

Constraints: edition 2024, stable toolchain only, `#![forbid(unsafe_code)]` in the core crate.

## Risks and mitigations

1. **Closure inference and compiler errors.** `app.get("/", |c: Context| async move { ... })` depends on inference plus a blanket impl. A beginner who writes the wrong shape may still see a trait error. Mitigation: `#[diagnostic::on_unimplemented]` messages on the handler trait, trybuild tests that pin the common mistakes (wrong signature, missing `.await`, returning the wrong type), and docs that show the exact accepted shapes.
2. **Boxing costs performance.** One allocation per call plus `Arc` clones per request may exceed the 10 to 15 percent budget against Axum on tiny routes. Mitigation: benchmark at the end of Phase 1 against a minimal Axum app, publish the setup with the numbers, and keep the generic fallback (above) available without changing user code. Measured and re-evaluated in `docs/handler-redesign.md` (#60 hotspot 2): the boxed-vs-generic delta is ~21 ns per layer, so the boxed decision stands until the revisit gates there fire.
3. **Buffering every request body.** Reading the full body up front costs memory and time on large uploads, and handlers that ignore the body still pay. Mitigation: size limit with 413 past it, and a streaming body API in Phase 2. If Phase 2 users need it sooner, the buffered read can move behind `body_json()`/`body_text()` internally.
4. **Lifetime papercuts in `Context`.** Params as owned strings avoid borrow fights, but `state()` returning a reference would fight with `next.run(c)` moving the context. Mitigation: owned params, `Arc<T>` from `state()`, and response headers cloned into each `Response` instead of borrowed from the context.
5. **Router mounting surprises.** Prefixing patterns at registration gets messy with wildcards (`app.route("/api", r)` where `r` has `/*rest`). Mitigation: define the rules in Phase 1 tests (trailing slash handling, wildcard at a mount point), and keep `Router` merging a string prefix operation with no hidden tree surgery.

6. **Fullstack scope creep.** Pages, components, styling, forms, and islands each could double the project. Mitigation: server rendering first (Phase 3), islands last and gated on a spike (Phase 5), and an example fullstack app as the Phase 3 exit test. If interactivity cannot be made simple, Kakuzu still ships as a server-rendered framework, which is a defensible product, not a failure.
7. **Macro and escaping bugs in `html!`.** A component system that escapes wrongly is an XSS machine. Mitigation: escape by default, `raw(...)` explicit and greppable, golden rendering tests per built-in component, and fuzz the attribute rendering path in Phase 3 if time allows.
8. **Wasm build complexity (if islands choose Rust-on-Wasm).** Users would need an extra toolchain target, and `kakuzu dev` must rebuild server and client on change. Mitigation: the Phase 5 spike measures total install-to-running time, and the JS option stays on the table.

Other risks worth tracking: Hyper HTTP/2 setup is more configuration than HTTP/1.1 (covered by a Phase 1 issue), and CORS defaults that are too permissive are a footgun (Phase 2 issue states the defaults explicitly).

## Revised phases

| Phase | Scope |
| --- | --- |
| 0 | This design doc |
| 1 | Core: router, Context, responses, errors, `listen()` |
| 2 | Real apps: onion middleware, JSON/form body parsing, shared state, nested routers, logger, CORS, static files, cookies |
| 3 | Fullstack: `Element`, `html!`, server rendering, layouts and metadata, built-in UI components, default stylesheet and theming, forms, one fullstack example app |
| 4 | Tooling: `kakuzu new`, `kakuzu dev` (rebuild and restart on change), `kakuzu build` |
| 5 | Validation helpers, WebSockets, SSE, test client, client islands (spike first), Tower compatibility layer |
| 6 | Launch: benchmarks vs Axum and Actix, docs site with a live component gallery, migration guides from Next.js, Hono, and Express |

## Decisions recorded (Phase 1 started)

1. MSRV: 1.88. Edition 2024 needs 1.85, but the trybuild dev-dependency requires rustc 1.88 (found via CI). Tested in CI.
2. License: MIT (single license file for now; revisit before the first crates.io release, see the release issue).
3. `listen()` prints nothing. The logger middleware prints per request.
4. Error JSON shape: `{"error": "..."}`.
5. `Router` is a fragment only, no `Router::listen()`.
6. Context builders return `Result<Response, Error>` (`c.text`, `c.json`, `c.status(...).json(...)`, `c.redirect`). Found during Phase 1: if a handler ends in a bare `Response`, Rust infers the async block return type as `Response` and any earlier `?` fails to compile. Returning a `Result` from the builders makes the documented examples compile as written.
7. Route syntax: users write Hono shapes (`:id`, `*path`), translated to matchit 0.9 syntax (`{id}`, `{*path}`) internally. The native brace form also works.

## Still open

1. File-based page routing like Next.js? Proposal: no in Phase 3. Explicit registration fits this framework's one-way principle and works without CLI code generation. Revisit in Phase 4 only if the CLI can generate the same `main.rs` registration from a pages directory, so the generated code stays readable and editable.
2. Async components? Proposal: sync components and async page handlers in Phase 3. Revisit after the example app shows whether the split hurts.
3. Client islands (Phase 5 spike): Rust-to-Wasm, generated JavaScript, or an existing frontend framework for islands only. Decided by measured bundle size and dev-loop time, not by preference.
4. Marketing site: coded with Kakuzu itself (dogfooding), as its own app in this repo, delivered page by page after Phase 3 components exist. The Phase 6 docs issue covers the built-in component gallery; the marketing pages (home, components, getting started, and follow-ups) are tracked separately.
