# Kakuzu

The fullstack web framework for the AI era.

Kakuzu is a small web framework for building fast apps with server-rendered pages, interactive islands, and a single deployable binary.

> **Alpha.** Kakuzu is in active development. APIs and tooling may change. Do not use it for security-critical production workloads yet.

## Why Kakuzu

- **HTML by default.** Pages render on the server. They load fast, are indexable, and work without a client runtime.
- **Islands when needed.** Add interactivity only to the parts that need it. Plain pages ship 0 bytes of JavaScript.
- **One binary.** Server, routes, and pages ship as one artifact.
- **Small surface area.** Explicit routes, plain handlers, predictable rendering.

## Quick look

```rust
use kakuzu::prelude::*;

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = App::new();

    app.get("/", |c: Context| async move {
        c.html(html! {
            <Layout title="Home">
                <h1>{ "Hello from Kakuzu" }</h1>
                <Counter initial=0 />
            </Layout>
        })
    });

    app.listen(3000).await
}
```

## Docs

- `kakuzu new my-app` — create a project
- `kakuzu dev` — run locally
- `kakuzu build` — build for production
- `app.get("/path", handler)` — define a route
- `c.html(view { ... })` — render server HTML
- `<Counter initial={0} />` — interactive island

Full docs: https://kakuzu-vercel.vercel.app/#docs

## Benchmarks (local microbenchmarks)

| Measure | Result | Notes |
|---|---:|---|
| Plain page JavaScript | 0 B | No client runtime on pages without islands |
| Counter island runtime | 674 B | Loaded only when used |
| JSON route throughput | ~22,532 req/s | Local keep-alive run, single connection |
| Deploy artifact | 1 binary | Server and pages together |

Run your own benchmarks for your workload.

## Status

Kakuzu is alpha. Expect breaking changes.

Security note: security hardening is in progress. Post-quantum transport is a design goal and should be treated as experimental until implemented and audited.

## License

MIT
