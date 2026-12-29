# Kakuzu architecture (Blood-native direction)

Date: 2026-12-28
Status: strategy/architecture draft. This document defines direction and constraints; it is not a claim that the pieces below are built.

## Context (actual repo state)

Kakuzu today is a small Rust web framework (workspace: `kakuzu` core, `kakuzu-macros`, `kakuzu-cli`, `site`) with:

- A boxed-handler HTTP core on tokio/hyper (`src/app.rs`, `src/handler.rs`, `src/server.rs`, `src/routing.rs` using `matchit`).
- Server-rendered HTML via an `Element` tree and `html!` macro (`src/element.rs`, `crates/kakuzu-macros`).
- A narrow JS-islands runtime (`src/islands.js`, 674 B at the time of `docs/islands-spike.md`) and default CSS (`src/kakuzu.css`).
- CLI scaffolding (`crates/kakuzu-cli`: `new`/`dev`/`build`), tests, benches, and Tower-compat.
- Design constraints already chosen: edition 2024, MSRV 1.88, `#![forbid(unsafe_code)]` in core, no custom TLS/crypto, explicit routes, server rendering by default.

The strategic direction changes the implementation language, not the product promise: **Kakuzu becomes a Blood-native web framework** (no Rust for new work) that ships server-rendered HTML, islands, a UI kit, 3D/audio/canvas capability, and a one-binary deploy. The current Rust codebase is the reference implementation and the behavior/spec source during migration, not dead weight to ignore.

## Product constraints (non-negotiable)

1. **Users install only Kakuzu.** They do not install a Blood toolchain, a Rust toolchain, Node, or a bundler. `kakuzu` is the single install and the single entrypoint.
2. **One binary deploy.** A built app is one deployable artifact (plus static assets beside it when needed; asset embedding is an explicit, measured choice, not a default assumption).
3. **HTML is the default surface.** Pages work without client JS. Interactivity is opt-in.
4. **Safe by default.** No custom crypto. TLS/crypto goes through audited FFI bindings (see `docs/blood-security-pq.md`). Alpha means no production security claims.
5. **Small, explicit surface.** Hono/Express-readable handlers, explicit route registration, predictable rendering. No hidden file-system magic required to understand request flow.

## Competitive frame (honest)

- **Taylor Otwell tweet (https://x.com/taylorotwell/status/2135507398039106009, 2026-12-22):** "First full-stack web framework written in Blood" (per the prompt's record of the tweet; the post content was not re-fetchable in this environment). This is real competitive pressure and a positioning signal. "First" is a marketing claim, not a technical property; it only matters if backed by shipped, verifiable milestones (installable CLI, runnable app, docs, reproducible benchmark, public release). Kakuzu's response is to ship a credible vertical slice, not to race on announcements.
- **anomalyco/rune** (`https://github.com/anomalyco/rune`, Rust, ~15k stars, "Native UI framework"): a native GPU UI framework. Different target. Rune optimizes native GPU-rendered UI; Kakuzu optimizes the web's native document model (HTML/CSS/HTTP) with server rendering. They overlap only at "native canvas/desktop rendering" as a secondary Kakuzu target. Kakuzu should not compete with Rune on GPU widget rendering; it should interop where a canvas surface is needed and stay HTML-first for web apps.
- **Next.js/React:** the default fullstack web baseline. Kakuzu wins only on measurable axes (JS shipped, deploy shape, cold start, latency, cognitive surface), not on ecosystem size.

## Target architecture

The system is a single `kakuzu` distribution with a Blood-implemented core and a small set of stable interfaces. Module boundaries (target names; mapping to Blood packages happens during the port):

```text
kakuzu (distribution)
├── kakuzu-core        runtime-agnostic app model: App, Router, Context, Request, Response, Error
├── kakuzu-router      method routers, params/wildcards, mount, 404/405, head/options policy
├── kakuzu-http        HTTP/1.1 (then HTTP/2) server, body limits, timeouts, graceful shutdown
├── kakuzu-tls         TLS interface + audited-FFI backend (PQ-hybrid policy); no custom crypto
├── kakuzu-ssr         Element/tree model, escaping, render_to_string, streaming HTML
├── kakuzu-view        html! / view macro (compile-time), component model, slots/layouts
├── kakuzu-islands     island compiler + runtime: hydration markers, manifest, code-split payloads
├── kakuzu-ui          accessible component kit + design tokens (kk-*), themeable CSS
├── kakuzu-assets      static files, content hashing, cache headers, manifest, optional embedding
├── kakuzu-data        form/json parsing, validation, cookies, sessions, CSRF primitives
├── kakuzu-realtime    SSE + WebSocket (bounded, explicit limits)
├── kakuzu-canvas      web canvas target (2D/WebGPU-facing scene graph) + 3D/audio hooks
├── kakuzu-native      native shell target (desktop/mobile) hosting a web view or canvas surface
└── kakuzu-cli         new/dev/build/test/doctor; manages bundled toolchain/assets; the only user tool
```

### Core (`kakuzu-core`)

- Owns `App`, `Router`, `Context`, `Response`, `Error`, middleware composition, and state injection.
- Defines the handler contract and error model (mirrors the current Rust design: one error type, `Result<Response, Error>` normalization, no panics across request boundaries).
- No I/O, no sockets, no TLS, no filesystem. This keeps routing/rendering/middleware testable in isolation (the role `kakuzu::test_client` plays today).
- State is explicit and typed. Missing/mistyped state is a handled error, not a crash.

### Router (`kakuzu-router`)

- One router per method, static > param > wildcard priority (current `matchit` behavior preserved).
- Explicit registration (`app.get(...)`, `app.route(prefix, router)`). Mounting prefixes at registration time.
- Automatic `HEAD` for `GET`; no implicit `OPTIONS` except CORS middleware. 404/405 are structured responses.
- File-system routing is out of scope until the CLI can generate/verify explicit registration; explicitness is a feature for readability and auditability.

### SSR (`kakuzu-ssr` + `kakuzu-view`)

- `Element` is a concrete, owned tree (tag/attrs/children/text/raw escape hatch). Escaping is the default; raw HTML is explicit and reviewable.
- `render_to_string` and streaming render both target the same tree. Streaming is the default for large pages once stable (first-byte wins without client JS).
- Components are plain functions returning `Element`. Data loading happens in async handlers; components receive plain data. Async components are deferred until the error/ordering model is proven.
- Layouts own `<html>/<head>`, metadata, asset links, and island manifests. Metadata is typed (title/description/og/canonical), not stringly ad hoc.

### Islands compiler (`kakuzu-islands`)

- Server renders the full component HTML (inert, meaningful without JS). The compiler emits a small manifest entry (island name, props JSON, mount point) and a code-split payload for that island only.
- Default payload is "no JS". A plain page ships 0 bytes of JS. A page with a counter ships only the counter runtime + island code.
- The island authoring language is a constrained, compilable subset (decision gated by a measured spike, not assumption): prefer Blood-to-WASM/JS compilation for "one language" only if bundle size, dev-loop, and toolchain portability meet budgets; otherwise keep a tiny JS runtime for narrow islands (the current 674 B model) and a Blood/WASM path for complex islands. The component/props/manifest contract stays stable across both.
- Hydration is explicit (`client:load`/`idle`/`visible` style semantics, or the minimal equivalent). No silent whole-page hydration.

### UI kit (`kakuzu-ui`)

- Ships as components + `kk-*` classed CSS + design tokens (`--kk-*`) with light/dark themes. No forced CSS framework.
- Built on native elements for correctness (`button`, `input/label`, `dialog`, `nav`, landmarks). Accessibility is acceptance criteria: focus visible, labels, contrast, keyboard operation, no skipped heading levels in examples.
- "Beautiful by default" is defined concretely: a shipped gallery page that renders every component, passes automated axe-style checks in CI, and is visually reviewed before release.

### Web canvas / 3D / audio (`kakuzu-canvas`)

- This is a **secondary surface**, not the web default. The web default remains HTML.
- `kakuzu-canvas` provides a canvas mount component (SSR renders a fallback/container; client hydrates a canvas island) and a small scene/input/audio abstraction.
- 3D/audio run client-side in the browser (WebGPU/WebGL2/Canvas2D + WebAudio) behind a capability-checked adapter; the server renders the shell, data, and fallback content.
- Native GPU UI is not Kakuzu's core competency. Where a native GPU shell is needed, integrate/embed rather than re-implementing a Rune-class renderer. Rune is the reference for "native GPU UI framework" scope; Kakuzu's canvas target is for product visuals/charts/3D scenes inside web/native shells.

### Native target (`kakuzu-native`)

- A thin host for desktop/mobile that runs the same Kakuzu app: either a webview hosting the SSR app or a canvas surface for graphics-heavy views.
- Shares routing, data, auth, and component logic with web. Platform bindings are isolated behind interfaces.
- This is post-web-core. It ships only after the web target is credible, because a weak web core makes a weak native shell.

### CLI (`kakuzu-cli`)

- The only tool users touch: `kakuzu new`, `kakuzu dev`, `kakuzu build`, `kakuzu test`, `kakuzu doctor`, `kakuzu add` (component/template).
- **Installs/manages the Blood toolchain internally** (pinned version, checksum-verified download, cached under a Kakuzu-managed directory). Users never invoke `blood` directly and never install a toolchain separately. `kakuzu doctor` reports the managed toolchain state.
- `dev`: file watch, rebuild, restart, clear error overlay, fast feedback. `build`: reproducible release binary (+ asset dir / manifest). `build` prints artifact size, JS bytes, and route table.
- Project templates compile and pass tests on creation (the bar the current CLI already sets).

## Why HTML/web-native is the right web target (and how native/canvas fits)

HTML is the web's native, durable interface. For a web framework, choosing HTML/HTTP as the default gives properties that canvas-first or JS-first frameworks buy back only with complexity:

- **Zero-JS baseline.** Content, forms, navigation, and auth work with no client runtime. This is a performance and resilience feature, not nostalgia.
- **Streaming and progressive rendering.** The server can send useful HTML immediately; the browser renders incrementally without a hydration gate.
- **Accessibility and semantics for free.** Native elements carry roles, focus, labels, and form behavior. A canvas-first app reimplements this badly or not at all.
- **Indexability and linkability.** URLs, documents, and metadata work by construction.
- **Security surface is well understood.** Escaping, CSP, cookies, CSRF, SameSite, and TLS policies map directly to web primitives. A custom rendering surface invents new ones.
- **Debuggability.** View source, network tab, curl, and HTTP semantics remain the debugging model.

How native/canvas fits without corrupting the model:

- Canvas is an **island** inside an HTML page (or a native shell surface), not the page model. The page owns routing, data loading, auth, and fallback content; the canvas owns pixels.
- 3D/audio workloads mount where they are justified (visualization, editor, game-like scene) and degrade to static/fallback content.
- Native target reuses the same routes/components/data contracts. "Native" is a host, not a second framework.

This is the opposite of a canvas-first UI framework (Rune's lane): Rune makes native GPU rendering the primary abstraction; Kakuzu makes the document the primary abstraction and treats GPU/canvas as an opt-in capability.

## 30/60/90 plan (ruthless priorities)

The rule: ship a verifiable vertical slice before widening scope. Every milestone has an artifact someone else can run.

### Days 0-30 — prove the Blood core (foundation, no breadth)

Priority: a Kakuzu app runs on Blood, end to end, with the install constraint real.

- **P0.** Freeze the public behavior spec from the Rust reference: routing, context, error model, SSR escaping, middleware order, cookie/form/json basics. (Source: current Rust tests and `docs/design.md`.)
- **P0.** Blood `kakuzu-core` + `kakuzu-router` + `kakuzu-http` (HTTP/1.1): `App`, router, context, response, one JSON route, one HTML route, one middleware. Port the smallest behavior set, not every feature.
- **P0.** `kakuzu-cli` (`new`, `dev`, `build`) that manages a pinned Blood toolchain download/checksum/cache. Verify on a clean machine: only `kakuzu` installed -> `kakuzu new` -> `kakuzu dev` works. This is the "only install Kakuzu" gate.
- **P0.** CI: build, tests, `kakuzu doctor`, and a smoke run of a generated app.
- **P1.** Security defaults that need no custom crypto: request/body size limits, timeouts, structured errors, no secret leaks, basic secure headers helpers.
- **Defer.** HTTP/2, WS/SSE, PQ TLS binding, native target, 3D/audio, islands compiler rewrite.

Exit criteria (measurable): clean-machine install produces a running app; 0-JS plain page renders; JSON route responds; request limit/timeouts enforced by tests; `kakuzu` is the only installed tool.

### Days 31-60 — become a real web framework (vertical slice)

Priority: server-rendered app with forms, components, and one deployable binary.

- **P0.** `kakuzu-ssr`/`kakuzu-view`: Element tree, escaping, layout, typed metadata, `render_to_string` + streaming path.
- **P0.** `kakuzu-ui` v0: tokens, base stylesheet, 8-10 primitives (Layout, Button, Input, Textarea, Card, Alert, Nav, Container), gallery page, accessibility checks in CI.
- **P0.** Forms + validation + PRG (Post/Redirect/Get) + CSRF primitive for cookie-auth flows. Works with JS disabled.
- **P0.** Static assets with content hashing + cache headers. `kakuzu build` emits one binary + asset manifest/dir; document the artifact contract.
- **P1.** Islands v0: keep the narrow JS runtime model (measured, 674 B baseline) with an explicit manifest/hydration contract; prove one interactive island on an otherwise static page.
- **P1.** Reverse-proxy TLS deployment guide (Caddy/nginx) with TLS 1.3 + PQ-hybrid config documented per `docs/blood-security-pq.md`.
- **Defer.** Blood-to-WASM island compiler, HTTP/3/QUIC, native shell, 3D/audio.

Exit criteria: example app (multi-page, form, layout, one island) builds to one binary; plain pages ship 0 JS; island page ships <= 2 kB gzip island runtime+code (budget, measured in CI); form flow works with JS disabled; clean-machine build works.

### Days 61-90 — harden, differentiate, prove

Priority: performance/security evidence and the "better than" claims.

- **P0.** `kakuzu-tls` interface and a prototype FFI binding to one audited PQ-capable stack (evaluate BoringSSL / aws-lc / OpenSSL 3.x + oqs provider; pick one, pin version + checksum). Hybrid `X25519MLKEM768` first, TLS 1.3 only by default, no silent downgrade. Interop test (curl/openssl/browser) for hybrid negotiation.
- **P0.** Bench suite (reproducible, published method): JSON route and SSR route throughput/latency, cold start, binary size, plain-page JS bytes, island JS bytes. Compare against a minimal Axum and a minimal Next.js app on the same machine; publish raw numbers and caveats.
- **P1.** `kakuzu-canvas` v0: canvas island mount + one 3D or audio demo (capability-checked, fallback content). Keep it isolated from core.
- **P1.** SSE/WebSocket with explicit limits (max message size, timeouts, backpressure policy).
- **P1.** `kakuzu doctor` security/deploy checks; SBOM/dependency pinning for the FFI TLS backend.
- **Defer (until after audit).** Any "production TLS/PQ ready" claim; native mobile target; broad component catalog.

Exit criteria: published benchmark report; PQ-hybrid TLS prototype negotiates in interop tests (clearly labeled prototype/unaudited); canvas demo runs as an island; no custom crypto in tree; all security claims scoped to "alpha / prototype / audited-not-yet".

## Security / PQ constraints

(Aligned with `docs/blood-security-pq.md`; this section makes the constraints binding for the architecture.)

- **No custom crypto.** No hand-rolled TLS, KEM, signatures, ciphers, RNG, or parsers for security protocols. Ever.
- **Audited FFI only for TLS/crypto.** Bind to an audited, actively maintained C stack through a small Blood FFI surface. Pin version and checksum; generate SBOM. Kakuzu exposes a narrow safe API; app code never touches raw unsafe crypto primitives.
- **PQ target (prototype, then audited).** TLS 1.3, hybrid key agreement `X25519MLKEM768` by default (classical + PQ, HNDL mitigation), classical fallback only as explicit opt-in, no silent downgrade. PQ signatures/certs are a later migration when ecosystem support is stable. QUIC/HTTP3 follows the same policy when added.
- **Alpha honesty.** Blood 0.0.26 is pre-alpha and its built-in crypto/TLS is early/unaudited (per `docs/blood-security-pq.md`). Until a Kakuzu PQ TLS stack is wired, tested, interop-verified, and externally audited, production deployment is "behind a reverse proxy configured for TLS 1.3 + PQ hybrid". No "secure/perfect/production-ready PQ" claims before that.
- **Secure defaults in the app layer:** strict body/header/connection limits, timeouts, structured errors without secret/stack leakage, `nosniff`/referrer/frame/permissions header helpers, HSTS configurable (off for localhost dev), cookies `Secure`/`HttpOnly`/`SameSite=Lax` by default, CSRF for cookie-auth forms, constant-time comparisons for tokens.
- **Verification before claims:** unit/integration tests for handshake policy, downgrade refusal, cert validation, limits, and headers; fuzzing for HTTP/header/multipart/WS parsers; interop matrix; load/slowloris tests; third-party audit before production TLS claims.

## What "better than Next/React and first Blood web frameworks" means (measurable)

These are targets/definitions, not claims. A claim is only valid when the measurement is reproducible and published.

### "Better than Next/React" (for the workloads Kakuzu targets)

| Axis | Measure | Target (v0, credible) | How measured |
| --- | --- | --- | --- |
| JS shipped (plain page) | bytes transferred | 0 B | build output + browser network log for a plain SSR page |
| JS shipped (interactive page) | gzip bytes of island runtime+code | <= 2 kB for counter-class island; report per island | build manifest / CI budget gate |
| Time to first useful HTML | TTFB + first HTML byte for SSR route | lower than equivalent Next.js SSR route on same machine; publish both | scripted curl + browser trace, cold/warm |
| Deploy artifact | artifact count/shape | 1 binary (+ static asset dir) vs Node runtime + node_modules + build output | `kakuzu build` output vs `next build` output inventory |
| Cold start | process start -> first 200 response | < 50 ms local target for minimal app; publish number | scripted start/healthcheck loop |
| Baseline throughput | req/s for JSON and SSR routes | >= minimal Axum baseline within noise, or explain gap; >= comparable Next.js Node server route | same bench harness, pinned versions, raw numbers |
| Dependency/runtime surface | what user installs/runs | 1 Kakuzu install; 0 Node/Blood/Rust toolchain for user | clean-machine quickstart script |
| Cognitive surface | concepts to ship a page+form+island | one handler model, one component model, explicit routes | count primitives in quickstart; doc review |

Non-goals for this claim: matching React/Next ecosystem size, package count, hosting integrations, or client-side SPA feature parity. Kakuzu competes on the server-rendered, low-JS, one-binary lane.

### "First Blood web framework" (verifiable, not rhetorical)

"First" is only meaningful with a public, dated artifact. The minimum bar:

1. A public repo/release with a Blood-implemented Kakuzu web server handling HTTP requests.
2. `kakuzu new && kakuzu dev` works on a clean machine with only Kakuzu installed.
3. A server-rendered HTML page + one JSON route + one form/PRG flow demonstrated.
4. Reproducible benchmark/doc showing the above (numbers, versions, date).
5. A tagged release/changelog entry marking the milestone.

Anything less (tweet, private prototype, "coming soon") is signal, not the milestone. The response to the Otwell tweet is to hit bar (1)-(5) with evidence.

## Key risks / open decisions

- **Blood maturity (0.0.26, pre-alpha).** Toolchain stability, stdlib gaps, FFI ergonomics, and perf will constrain pace. Mitigation: keep the managed-toolchain pin, isolate FFI, port the smallest vertical slice first.
- **"Only install Kakuzu" vs toolchain reality.** Bundling/managing Blood means Kakuzu owns toolchain distribution, version pinning, checksums, and platform support. This is product work, not incidental.
- **Islands authoring.** Blood-to-WASM/JS is attractive but must clear bundle/dev-loop/portability budgets. The JS-runtime fallback (proven small) stays until measured otherwise.
- **Native/canvas scope creep.** 3D/audio/native are differentiators but can starve the web core. They remain P1/post-core and ship as islands/hosts, not core rewrites.
- **PQ TLS backend choice.** BoringSSL/aws-lc/OpenSSL+oqs differ in footprint, API, and PQ support. Decide with a matrix (license, hybrid support, audit history, build portability, FFI surface) before binding.
- **Performance claims.** Microbenchmarks are easy to game. Publish method, workload, hardware, versions, and raw numbers; keep `docs/benchmarks.md` honest.

## Summary

Kakuzu's bet: the web's native model (HTML/HTTP/SSR) plus a tiny opt-in island/canvas layer, shipped as one binary, implemented in Blood, with a Kakuzu-only install. It does not try to out-React React or out-Rune Rune. It tries to be the smallest credible fullstack web framework where the fast path is the default path, and every "better/first/secure" claim is backed by a runnable artifact and a number.
