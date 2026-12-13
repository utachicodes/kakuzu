# Changelog

Format: newest first. Pre-1.0 policy lives in `docs/release.md`.

## Unreleased

No releases yet. Features below are on `main`, unpublished.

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
- Client islands: Counter component + JS runtime (see
  `docs/islands-spike.md`)
- Tower compatibility layer behind the `tower-compat` feature

### Marketing site

- `kakuzu-site` workspace app: home page built with Kakuzu itself.
  Further pages land one PR at a time.
