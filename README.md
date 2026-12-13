# Kakuzu

Kakuzu is a fullstack Rust web framework for developers coming from Hono, Express, Deno, Bun, or Next.js. Write Rust like you write Hono. Ship pages and components like Next.js, as one Rust binary.

Status: Phases 1 to 5 are implemented (core, real apps, fullstack components, CLI, validation, realtime, test client, islands, Tower compat). There is no published crate yet, so run it from a clone: `cargo run --example hello` or `cargo run --example fullstack`.

## Quick start (planned API)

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

## Pages and components (planned API)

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
| Interactivity | Opt-in client islands (Phase 5), so only interactive parts ship browser code | Components hydrate in the browser by default |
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

No benchmark numbers are published yet. Phase 6 includes benchmarks against Axum and Actix-web with the method stated next to the results.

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
| 5 | Validation, WebSockets, SSE, test client, client islands, Tower compatibility | Done |
| 6 | Benchmarks, docs site with component gallery, migration guides (Next.js, Hono, Express), marketing site coded with Kakuzu itself | Done (crates.io publishing pending maintainer decision, see docs/release.md) |

Each phase is tracked as GitHub issues and milestones in this repository. Work stops at the end of each phase for review.

## Guides

- [Design doc](docs/design.md) - API decisions and rationale
- [Benchmarks](docs/benchmarks.md) - method and measured numbers vs Axum
- [Coming from Next.js](docs/migrations/nextjs.md)
- [Coming from Hono](docs/migrations/hono.md)
- [Coming from Express](docs/migrations/express.md)
- [Rust concepts you will actually meet](docs/rust-concepts.md)
- [Changelog](CHANGELOG.md) and [release checklist](docs/release.md)

## License

MIT, see [LICENSE](LICENSE). Confirming the license before the first release is tracked in the issues.
