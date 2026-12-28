# Changelog

Format: newest first. Pre-1.0 policy lives in `docs/release.md`.

## Unreleased

### Security

- Server read timeouts and a connection cap (#71). `App::listen`/`serve`
  now disconnect a client that takes more than 30 seconds to send its
  request head (this also bounds an idle keep-alive wait and a socket that
  never sends a byte), answer 408 when a request body is not fully received
  within 30 seconds (a deadline on the whole body, so trickled bytes do not
  extend it), cap open connections at 10,000 (excess clients wait in the OS
  accept queue), and back off exponentially instead of spinning when
  `accept` fails with EMFILE and similar. HTTP/2 connections get keep-alive
  pings. Tunable with `App::header_read_timeout`, `App::read_timeout` and
  `App::max_connections`. Finished connection tasks are now reaped as they
  end instead of accumulating until shutdown.

### CI

- Auto-tag workflow: when the workspace version on `main` is not tagged yet,
  run fmt/clippy/test/docs checks (stable + MSRV) then push the matching `v*` tag
  for the release workflow.
- Fixed: the release workflow never ran for automatic tags, because
  GitHub starts no workflow for a tag pushed with `GITHUB_TOKEN`.
  Publishing is now a manual dispatch from `main` naming the tag
  (`gh workflow run release.yml -f tag=vX.Y.Z -f dry_run=false`).
  The tagged commit must be on `main`, and auto-tag only tags `main`.
- Fixed: doubled word in the LICENSE text.
- Dry runs now verify `kakuzu` and `kakuzu-macros` together, so they
  pass before the first release.
- Package metadata: `LICENSE`, README and repository links for
  `kakuzu-macros`; docs.rs builds `kakuzu` with all features.
- Fixed: the MSRV 1.88 build failed on a fresh dependency resolve. The
  workspace now uses resolver 3 (prefers `rust-version`-compatible
  releases), with extra dev-only version caps for the benchmark's
  Actix-web tree.

No releases yet. Features below are on `main`, unpublished.

### Performance (#60 hotspot 3)

- Single-pass response assembly: the `Response` header map is moved
  into the wire `http` response instead of being rebuilt header by
  header; `&str`/`&String` HTML bodies copy straight into `Bytes`
  via the new defaulted `IntoHtml::into_html_bytes`, and the new
  `html_static` builders (`Response`/`Context`/`StatusBuilder`)
  serve `'static` literals with no body copy at all. Additive only;
  no existing API changes.

### Phase 1: core

- App/Router with static, `:param`, and `*wildcard` routes (matchit)
- Context (params, query, headers), text/json/html/status/redirect
  responses, one Error type with JSON error bodies
- Boxed handlers with readable compiler errors (trybuild tests)
- hyper TCP server: HTTP/1.1 and HTTP/2, graceful shutdown

### Phase 2: real apps

- Onion middleware + Next, router-local middleware, nested routers
- JSON/text/form body parsing with size limits, shared state
- Built-in logger, CORS, static files middleware; cookies

### Phase 3: fullstack

- Element component model with escaping-by-default rendering
- `html!` macro (kakuzu-macros), server-rendered pages via `c.html`
- Layout/metadata, built-in UI components, default stylesheet and
  theming, JS-free forms (Post/Redirect/Get)
- `examples/fullstack.rs` guestbook app

### Phase 4: tooling

- `kakuzu new` (api and fullstack templates), `kakuzu dev` (rebuild
  and restart on change), `kakuzu build` (release binary to dist/)

### Phase 5: extras

- Validation trait and `body_json_validated`
- Server-sent events, WebSockets (feature-gated, on by default)
- In-process test client (`app.request`)
- Client islands: Counter-only island + JS runtime, inert without
  JS (see `docs/islands-spike.md`)
- Tower compatibility layer behind the `tower-compat` feature

### Phase 6: launch (partial)

Shipped:

- Benchmarks vs Axum and Actix-web with method and caveats
  (`docs/benchmarks.md`, PR #52 for Axum; #56 for Actix-web)
- Migration guides from Next.js, Hono, and Express, plus
  `docs/rust-concepts.md` (PR #52)
- Release checklist (`docs/release.md`, PR #52)
- Marketing site home page (PR #49), live components gallery
  (PR #53, closes #41), getting-started page (PR #54), and docs
  landing page (PR #55, closes #45)

Outstanding:

- #44: first release (the checklist exists; publishing and its
  license/MSRV confirmations are still open)

### Marketing site

- `kakuzu-site` workspace app: home (PR #49), components gallery
  (PR #53), getting-started (PR #54), and docs landing (PR #55)
  pages built with Kakuzu itself.

### Release automation (unpublished)

- `.github/workflows/release.yml`: `v*` tag pushes verify the tag
  against the Cargo.toml versions, re-run the CI gates (stable +
  MSRV 1.88), and publish `kakuzu-macros` then `kakuzu` to crates.io;
  manual dispatches default to a dry run. Real publishing needs the maintainer-managed `CARGO_REGISTRY_TOKEN`
  secret — see `docs/release.md`.
