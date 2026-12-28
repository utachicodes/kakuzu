<div align="center">

<img src="blood/web/site/public/icon.svg" width="112" alt="Two glowing green eyes">

# Kakuzu

**Write Blood. Ship the web.**

The fullstack web framework for the AI era.

[![CI](https://github.com/utachicodes/kakuzu/actions/workflows/ci.yml/badge.svg)](https://github.com/utachicodes/kakuzu/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-black.svg)](LICENSE)
[![Status](https://img.shields.io/badge/status-alpha-f4a261.svg)](https://github.com/utachicodes/kakuzu)
[![Website](https://img.shields.io/badge/web-kakuzu-2f6f95.svg)](https://kakuzu.utachi.website)

[Website](https://kakuzu.utachi.website) · [Docs](https://kakuzu.utachi.website/start) · [GitHub](https://github.com/utachicodes/kakuzu)

</div>

---

> **Alpha.** Kakuzu is in active development. APIs and tooling may change. Do not use it for security-critical production workloads yet.

The Blood version of Kakuzu lives in [`blood/web`](blood/web). It serves the website, which ships no JavaScript. It has accounts and a one-command starter, and it is newer and smaller than the Rust version below.

```sh
curl -fsSL https://kakuzu.utachi.website/new.sh | sh -s my-app
```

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

## Install (alpha, from source)

Kakuzu is not on crates.io yet. Install the `kakuzu` CLI from this repo (requires Rust 1.88+):

```sh
git clone https://github.com/utachicodes/kakuzu.git
cd kakuzu
cargo install --path crates/kakuzu-cli
```

This installs the `kakuzu` binary. Confirm it:

```sh
kakuzu --version
```

Then create and run an app:

```sh
kakuzu new my-app
cd my-app
kakuzu dev
```

Open `http://localhost:3000` (or the port you passed with `--port`).

## Docs

- `kakuzu new my-app` create a project
- `kakuzu dev` run locally
- `kakuzu build` build for production (outputs `dist/<binary>` and `dist/assets/` when present)
- `app.get("/path", handler)` define a route
- `c.html(view { ... })` render server HTML
- `<Counter initial={0} />` interactive island
- `SessionCookie` / `CsrfConfig` small auth primitives (session-id cookie + CSRF check; no full auth provider)

Full docs: https://kakuzu.utachi.website/start

## Deploy

Kakuzu apps are long-running server binaries. Build with `kakuzu build`, then
run `./dist/<your-app>` on any host that runs persistent processes (VM,
container platform, etc.). Set `PORT` to control the listen port.

See [`docs/deploy.md`](docs/deploy.md) for the binary layout, a Docker example,
reverse proxy config, and hosting notes (Vercel is not a fit for a long-running
server binary).

## Auth primitives

See [docs/auth.md](docs/auth.md) for session cookie and CSRF helpers (alpha, minimal).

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

The Blood-native core is in progress on [PR #94](https://github.com/utachicodes/kakuzu/pull/94). The current working app in `main` is the Rust implementation.

Security note: security hardening is in progress. Post-quantum transport is a design goal and should be treated as experimental until implemented and audited.

## License

MIT
