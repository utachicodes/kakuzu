# Kakuzu

Kakuzu is a Rust web framework for developers coming from Hono, Express, Deno, or Bun. Write Rust like you write Hono.

Status: Phase 0 (design) is complete. There is no published crate yet. The API below is the target API from the design doc, and it may change during Phase 1.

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

## How it compares

| | Kakuzu | Axum | Actix-web |
| --- | --- | --- | --- |
| Handler | A closure taking one `Context` | A function taking extractors | A function taking extractors |
| Route param | `c.param::<u32>("id")?` | Path extractor, then parse | `web::Path<T>` |
| Error handling | Return `Result<Response, Error>`, use `?` anywhere | `IntoResponse` for your error type | Error types per handler |
| Middleware | Onion model, like Hono | Tower layers | Middleware traits and wraps |
| State | `c.state::<T>()?` returns `Arc<T>` | `State<T>` extractor | `web::Data<T>` |

No benchmark numbers are published yet. Phase 5 includes benchmarks against Axum and Actix-web with the method stated next to the results.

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

## Project status and roadmap

| Phase | Scope | Status |
| --- | --- | --- |
| 0 | Design doc | Done, see [docs/design.md](docs/design.md) |
| 1 | Core router, Context, responses, errors, `listen()` | Not started |
| 2 | Middleware, body parsing, state, nested routers, logger, CORS, static files, cookies | Not started |
| 3 | `kakuzu new` and `kakuzu dev` CLI | Not started |
| 4 | Validation, WebSockets, SSE, test client, Tower compatibility | Not started |
| 5 | Benchmarks, docs site, migration guides | Not started |

Each phase is tracked as GitHub issues and milestones in this repository. Work stops at the end of each phase for review.

## License

MIT, see [LICENSE](LICENSE). Confirming the license before the first release is tracked in the issues.
