# Kakuzu

Kakuzu is a fullstack Rust web framework for developers coming from Hono, Express, Deno, Bun, or Next.js. Write Rust like you write Hono. Ship pages and components like Next.js, as one Rust binary.

Status: Phases 1 to 5 are done, and Phase 6 is partially done. Phase 6 shipped: benchmarks vs Axum and Actix-web, migration guides, rust-concepts guide, and the release checklist (PR #52, #56), plus the marketing home page (PR #49), the live components gallery (PR #53, closing #41), the getting-started page (PR #54), and the docs landing page (PR #55, closing #45). Outstanding: the #44 release itself (including crates.io publishing). There is no published crate yet, so run it from a clone: `cargo run --example hello`, `cargo run --example fullstack`, or `cargo run --example realtime`.

Blood-native core work is in progress under `blood/` (scaffold, not feature-parity). Users install Kakuzu only; they do not install Blood separately.

## Quick start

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

`app.middleware()` replaces Hono's `app.use()` because `use` is a Rust keyword.

## Pages and components

APIs and pages live in the same app and the same binary. A component is a Rust function that returns markup. Pages render on the server, so the default page ships no JavaScript.

```rust
fn Badge(label: &str) -> Element {
    html! { <span class="kk-badge">{ label }</span> }
}

app.get("/", |c: Context| async move {
    let title = "Home";
    c.html(html! {
        <Layout title={ title }>
            <h1>{ "Welcome" }</h1>
            <Badge label="new" />
        </Layout>
    })
});
```

Text is escaped by default. Reaching for raw HTML is an explicit choice, not the default.

How this compares with Next.js:

| | Kakuzu | Next.js |
| --- | --- | --- |
| Page route | Explicit route returning a component: `app.get("/", ...)` | A file under `app/` becomes a route |
| Component | Rust function returning `Element`, written with `html!` | TSX function returning JSX |
| Data | The async handler or component awaits the database or shared state directly | Server components, `getServerSideProps`, server actions |
| Default JavaScript shipped | None. Pages are server-rendered HTML | React runtime, unless the page is fully static |
| Interactivity | Opt-in client island (Phase 5): the shipped island is Counter-only and inert without JS (see [docs/islands-spike.md](docs/islands-spike.md)), so only opted-in parts ship browser code | Components hydrate in the browser by default |
| Deploy | One static binary, Rust toolchain at build time | Node.js runtime |

Being explicit about routes is a deliberate difference from Next.js file routing. One `main.rs` shows every route. File-based routing by the CLI is an open question in the design doc, not a promise.

## How it compares

| | Kakuzu | Axum | Actix-web |
| --- | --- | --- | --- |
| Handler | A closure taking one `Context` | A function taking extractors | A function taking extractors |
| Route param | `c.param::<u32>("id")?` | Path extractor, then parse | `web::Path<T>` |
| Error handling | Return `Result<Response, Error>`, use `?` anywhere | `IntoResponse` for your error type | Error types per handler |
| Middleware | Onion model, like Hono | Tower layers | Middleware traits and wraps |
| State | `c.state::<T>()?` returns `Arc<T>` | `State<T>` extractor | `web::Data<T>` |

Measured 2026-12-13 on an Apple M3 Pro (1 sequential keep-alive connection, loopback; shared dev machine under background load, wide confidence intervals — rerun before quoting): JSON Kakuzu 44.381µs vs Axum 37.568µs vs Actix-web 42.016µs; page Kakuzu 55.849µs vs Axum 43.346µs vs Actix-web 37.049µs. Method, CIs, and caveats (single connection; no connection churn, concurrency, TLS, or other hardware) are in [docs/benchmarks.md](docs/benchmarks.md).

## Coming from Hono or Express?

| Hono / Express | Kakuzu |
| --- | --- |
| `app.use(mw)` | `app.middleware(mw)` |
| `c.req.param("id")` | `c.param("id")?` |
| `c.req.query("page")` | `c.query("page")?` |
| `await c.req.json()` | `c.body_json().await?` |
| `c.json(obj)` | `c.json(obj)` |
| `c.status(201).json(obj)` | `c.status(201).json(obj)` |
| thrown error, caught by framework | `Err` returned, converted to a JSON error response |

Differences from Hono, and why:

- Handlers are Rust closures, not JavaScript functions. The closure must take `Context` by value and the block must be `async move` so it can own the context.
- Errors are values. There is no `throw`. Return `Err(...)` or use `?` and let the framework build the response.
- `app.use` becomes `app.middleware` because `use` is a keyword.

## Design principles

1. Familiar first. API shapes follow Hono and Express where Rust allows it.
2. Readable errors. Ordinary usage should not produce trait bound walls. Prefer concrete types and boxed handlers.
3. `?` works everywhere. Any error converts into a sensible HTTP response.
4. One `Context` object. No ten extractor types to learn.
5. Defaults that work, plus the raw request when you need it.
6. Fast enough. The target is within about 10 to 15 percent of Axum on standard benchmarks. Simplicity wins over the last few percent.
7. Server by default. Pages render on the server and ship no JavaScript unless a component opts in to browser interactivity.

## Project status and roadmap

| Phase | Scope | Status |
| --- | --- | --- |
| 0 | Design doc | Done, see [docs/design.md](docs/design.md) |
| 1 | Core router, Context, responses, errors, `listen()` | Done |
| 2 | Middleware, body parsing, state, nested routers, logger, CORS, static files, cookies | Done |
| 3 | Fullstack: SSR pages, components, built-in UI components, styling and theming, forms | Done |
| 4 | `kakuzu new`, `kakuzu dev`, and `kakuzu build` CLI | Done |
| 5 | Validation, WebSockets, SSE, test client, client island (Counter-only, inert without JS — see [docs/islands-spike.md](docs/islands-spike.md)), Tower compatibility | Done |
| 6 | Benchmarks, docs site with component gallery, migration guides (Next.js, Hono, Express), marketing site coded with Kakuzu itself | Partially done — shipped: benchmarks vs Axum and Actix-web, migration guides, rust-concepts, release checklist (PR #52), marketing home (PR #49), components gallery (PR #53, closes #41), getting started (PR #54), docs landing page (PR #55, closes #45). Outstanding: #44 release (incl. crates.io publishing) |

Each phase is tracked as GitHub issues and milestones in this repository.

## Guides

- [Design doc](docs/design.md) - API decisions and rationale
- [Benchmarks](docs/benchmarks.md) - method and measured numbers vs Axum and Actix-web
- [Coming from Next.js](docs/migrations/nextjs.md)
- [Coming from Hono](docs/migrations/hono.md)
- [Coming from Express](docs/migrations/express.md)
- [Rust concepts you will actually meet](docs/rust-concepts.md)
- [Changelog](CHANGELOG.md) and [release checklist](docs/release.md)

## License

MIT, see [LICENSE](LICENSE). MIT is recorded in [docs/design.md](docs/design.md) and `Cargo.toml` (`license = "MIT"`, MSRV 1.88); the still-open confirmation (MIT-only vs MIT OR Apache-2.0, and the MSRV floor) before the first release lives in #44 and [docs/release.md](docs/release.md).
