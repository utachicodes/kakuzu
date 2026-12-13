# Handler dispatch redesign spike (#60 hotspot 2)

Status: spike / RFC. No code change is proposed for merge with this
document. It records measured evidence and the options for removing
per-request `Box::pin` / `Arc<dyn Fn>` handler dispatch, so the
decision can be revisited with data instead of opinion. Input issue:
[#60](https://github.com/utachicodes/kakuzu/issues/60), hotspot 2
(per-request boxed handler futures). Background: `docs/design.md`
("How handlers are stored and called", Risks item 2) and
`docs/benchmarks.md`.

Measured 2026-12-13 on an Apple M3 Pro (arm64, macOS), rustc 1.100.1,
release profile. System load during the run was elevated (1-minute
average 4.5–7, 15-minute ≈ 10.6, falling); treat the absolute numbers
as indicative and the min-of-rounds as the least load-inflated
estimate. Two full bench runs agreed within ~5% per leg.

## Question

Can Kakuzu stop paying one heap allocation plus virtual dispatch per
handler call (and per middleware layer) per request, without breaking
the public API — in particular, keeping the Hono-style snapshot
`app.get("/", |c: Context| async move { c.text("ok") })` written as
statements on a `let mut app`? If not, what exactly would break, and
what measured threshold should reopen the question?

## Current dispatch (Option A mechanics)

Registration erases each handler once:
`App::get::<H: Handler>` (`src/app.rs:137`) calls
`box_handler(handler)` (`src/handler.rs:71`), which stores an
`Arc<BoxedHandler>` — `dyn Fn(Context) -> Pin<Box<dyn Future<...>>>`
(`src/handler.rs:68`). Middleware is erased the same way
(`box_middleware`, `src/handler.rs:114`). The route table therefore
holds homogeneous `Arc`s (`src/app.rs:16`, `src/app.rs:23`), the
`Built` table is built once per serve (`src/server.rs:44`), and
heterogeneous closures coexist in one table. (The per-call
route-table rebuild in the test client, `src/test_client.rs:85`, is a
test-path artifact, not the server hot path.)

Per request, dispatch (`src/server.rs:263`) clones the handler `Arc`
into the endpoint, then `run_at` (`src/next.rs:43`) walks the
middleware chain. Each layer (handler or middleware) pays:

- one `Arc` clone (handler: `src/server.rs:263`; each middleware:
  `src/next.rs:50`; plus a chain-`Arc` clone per `Next::run`,
  `src/next.rs:39`),
- one `dyn Fn` virtual call (`src/next.rs:56`, `src/next.rs:59`),
- one `Box::pin(async move { fut.await.into_result() })` allocation
  (`src/handler.rs:63` handler, `src/handler.rs:105` middleware;
  built-in middleware box likewise, `src/middleware.rs:37`, `:169`,
  `:267`),
- one virtual `poll` through `Pin<Box<dyn Future>>`,
- the `Context` (352 bytes, measured below) moved by value into the
  user future and again into the wrapper future.

With `M` middleware layers that is `1 + M` allocations, `1 + M`
virtual calls into handlers, and `1 + M` virtual polls per request.

## Measured cost

Method: a scratch crate in `/tmp/kakuzu-dispatch-bench` (path-depends
on this crate; not committed, following the #60 scratch-bench
practice). `Context::new` is `pub(crate)`, so the bench replicates
the exact shapes of `src/handler.rs` with a stub context padded to
`size_of::<kakuzu::Context>()` = 352 bytes and a stub `u16` output.
`HandlerOutput::into_result` is omitted (identity on the Ok path).
Each leg runs 2,000,000 iterations × 7 rounds inside one
current-thread runtime; futures are ready on first poll. Default
release profile (no LTO), matching the repo bench, which sets no
profile overrides. The generic prototype leg (Option D sketch) is a
real, compiling trait in the scratch crate:

```rust
trait GenericHandler {
    fn call_generic(&self, c: StubCtx) -> impl Future<Output = u16> + Send;
}
impl<F, Fut> GenericHandler for F
where F: Fn(StubCtx) -> Fut + Send + Sync, Fut: Future<Output = u16> + Send {
    fn call_generic(&self, c: StubCtx) -> impl Future<Output = u16> + Send {
        let fut = self(c);
        async move { fut.await }   // stack wrapper, no Box::pin
    }
}
```

Median and min ns/iter (first of two runs; second run within ~5%):

| Leg | What it isolates | Median | Min |
| --- | --- | ---: | ---: |
| `direct_floor` | closure call, concrete future, nothing else | 5.58 | 5.44 |
| `generic_afit` | Option D prototype (stack wrapper, no box, no vcall) | 11.52 | 11.46 |
| `boxed_static` | blanket impl without the `Arc<dyn Fn>` (Box::pin only) | 26.68 | 26.22 |
| `boxed_arc` | current dispatch: Arc clone + dyn Fn vcall + Box::pin | 32.32 | 32.12 |
| `arc_clone_only` | decomposition: Arc clone + drop | 3.85 | 3.73 |
| `box_pin_drop` | decomposition: Box::pin of a context-sized future, create + drop, no poll | 18.78 | 18.63 |
| `mw3_boxed` | 3 middleware layers + handler, current style | 152.24 | 150.30 |
| `mw3_generic` | 3 nested stack layers + generic handler | 57.23 | 56.23 |

Real-crate sanity leg in the same binary:
`App::request("/")` through the test client measured 728 ns/iter at
20,000 iterations. That path rebuilds the route table per call
(`src/test_client.rs:85`), so it is an upper bound on in-process
test-path cost, not the server hot path; its role here is only to
show the order of magnitude of full in-process dispatch including
`Context::new` and the handler body.

Reading the decomposition:

- The boxed future is 360 bytes (`size_of_val` of the user async
  block holding one 352-byte stub context) — one ~360-byte
  allocation per handler/middleware layer per request.
  `Box::pin` create + drop alone is 18.8 ns.
- `boxed_static − box_pin_drop ≈ 8 ns` is the extra virtual poll
  through `Pin<Box<dyn Future>>` and wrapper entry.
- `boxed_arc − boxed_static ≈ 5.6 ns` is the `Arc` clone (3.9 ns
  standalone) plus the `dyn Fn` virtual call.
- The AFIT prototype is **not free**: the still-needed output
  normalization wrapper costs a stack copy of the context-sized
  future, landing at 11.5 ns vs the 5.6 ns floor. The honest
  per-layer saving from going fully generic is therefore
  `32.3 − 11.5 ≈ 21 ns` for a handler, and `152.2 − 57.2 ≈ 95 ns`
  for a 3-middleware chain — not the full boxed cost. The
  `Context`-by-value moves themselves (~352-byte copies per layer)
  are paid in both designs.
- Against the network harness (#60: 25–53 µs per request on
  loopback; `docs/benchmarks.md`: Kakuzu within 0.3–0.8% of Axum,
  overlapping intervals), 21 ns is 0.04–0.08% and even the
  3-middleware delta is ≤ 0.4% — far below that harness's noise
  floor. Against framework-only in-process time it is a few
  percent. Only a CPU-saturated in-process measurement (which does
  not exist yet — #60 hypothesis 6) could make this delta the
  deciding factor.

Caveats: replica output is `u16`, not `Response`; `into_result`,
`Context::new`, routing, response building, and Hyper are excluded
(common-mode across legs, but they dominate real per-request work —
#60's `sample` profile found Kakuzu-named leaves in single-digit
samples out of 271 busy samples). The stub context is zeroed per
iteration in every leg. Load was elevated; medians/mins are
indicative.

Correction to #60's premise: Axum 0.8.9 does **not** avoid per-request
future boxing in its blanket handler impl — its `Handler` impls set
`type Future = Pin<Box<dyn Future<Output = Response> + Send>>` and
`Box::pin(async move { ... })` per call (axum 0.8.9,
`src/handler/mod.rs:214` and the macro-generated impls, observed in
the local cargo registry), and routes are stored as boxed services.
That is consistent with `docs/benchmarks.md` parity: both frameworks
pay roughly one allocation per handler call today. Actix-web was not
re-examined in this spike.

## Options

### A. Status quo boxed dispatch

Keep `Arc<BoxedHandler>` / `Arc<BoxedMiddleware>` storage and the
blanket impls exactly as-is. Cost: ~21 ns per layer per request
over the generic prototype (measured above). Benefits: heterogeneous
routes in one table, closures stay one-liners, registration style
(`let mut app; app.get(...); app.get(...);`) unchanged, handler
compiler errors stay pinned by `#[diagnostic::on_unimplemented]`
(`src/handler.rs:46`) and the trybuild UI tests. This is the Phase 0
decision in `docs/design.md`; nothing measured contradicts it.

No non-breaking internal trim worth landing alone was found: the
wrapper future already holds nothing but the user future
(`src/handler.rs:63`), the `Arc` clones are 3.9 ns each, and
borrowing the handler in `dispatch` instead of cloning
(`src/server.rs:263`) would require lifetimes on the public `Next`
type (see Option C notes) — a break to save single-digit ns.

### B. Generic `App` / `Router` over handler types

Make `App` (and `Router`) generic over accumulated handler and
middleware types — each `get`/`middleware` call returns a *new* app
type, and dispatch is monomorphized per route. This is the only
variant that actually removes the per-layer allocation for arbitrary
user closures (~21 ns/layer measured potential).

Breakage surface (all public):

- `App` and `Router` gain type parameters: every signature that
  names them changes — `App::with_state`/`body_limit`/`listen`/
  `serve`, `App::get`…`options` (`src/app.rs:137`-`169`),
  `App::middleware` (`src/app.rs:96`), `App::route`
  (`src/app.rs:103`), all `Router` builders (`src/app.rs:291`,
  `310`-`345`), `App::into_tower_service` (`src/tower_compat.rs:27`),
  and `TestRequestBuilder<'a>` / `App::request` /
  `request_builder` (`src/test_client.rs:51`, `:168`, `:188`).
- The `&mut self -> &mut Self` registration style **cannot survive**:
  a method on `&mut App<H1>` cannot turn it into `App<H2>`. Every
  existing app — examples, `site/`, the CLI-generated template
  (`crates/kakuzu-cli/src/templates.rs:55`), all tests — writes
  statements on a `let mut app`. Option B forces by-value chaining
  (`App::new().get(...).get(...)`) throughout. Closures stay
  one-liners; the registration style does not.
- Mounting heterogeneous routers (`app.route(prefix, router)`,
  `src/app.rs:103`, `src/app.rs:345`) has no generic answer: the
  merged route table contains differently-typed handlers per route.
  Options are boxing at the mount boundary (partial benefit, hybrid
  semantics to explain) or a type-level append over a handler-list
  type (compile times and inference errors grow with route count;
  `docs/design.md` Risk 1 becomes the daily experience, and the
  trybuild-pinned diagnostics in `tests/ui/` must be rewritten).
- `BuiltRoute.handler: Arc<BoxedHandler>` (`src/app.rs:23`) becomes
  type-indexed storage; there is no std heterogeneous vector, so
  the table design itself is a research project.

Ergonomics verdict: closure syntax preserved, everything around it
broken. This is a framework rewrite, not a refactor.

### C. Enum-erased handler variants (internal)

Replace the `Arc<dyn Fn>` endpoint/middleware storage with a
`pub(crate)` enum, e.g. middleware kinds `Logger | Cors |
StaticFiles | Closure(Arc<BoxedMiddleware>)`, dispatched by `match`
in `run_at`. Arbitrary user closures still land in the boxed variant
— there is no way to erase an unknown closure type without some
boxing — so the handler delta disappears only for closure handlers.
To also drop the `Box::pin` for the built-ins, their concrete
futures must be awaited through an enum-of-futures type (three
variants today; every future built-in adds one, and the enum is
sized by its largest variant). Returning each concrete future and
boxing just it saves only the vcall + clone (~5 ns/layer, per the
decomposition above).

Breakage surface: none public, **provided the enum stays
`pub(crate)`**. `Next` is public but its fields are `pub(crate)`
(`src/next.rs:30`-`34`) and `Endpoint` is `pub(crate)`
(`src/next.rs:10`), so swapping the stored representation is
internal. The cost is maintenance coupling: built-in middleware stop
being independent `Middleware` impls (`src/middleware.rs:31`, `:158`,
`:258`) and become enum variants with inherent async methods.

Ergonomics verdict: unchanged for users. Expected gain: up to ~21 ns
per built-in middleware layer per request (logger/CORS are common),
zero for user handlers. Worth doing only bundled with other dispatch
work and only after the in-process bench in the gates below exists
to prove it.

### D. Async-fn-in-trait (RPITIT) trait signatures

Change `Handler::call_handler` (`src/handler.rs:52`) and
`Middleware::call_middleware` (`src/handler.rs:86`) from returning
`Pin<Box<dyn Future<...>>>` to `-> impl Future<...> + Send` (AFIT).
The scratch prototype compiles and runs under the MSRV toolchain
(`cargo +1.88 check --release` passes; AFIT/RPITIT are stable well
before 1.88), so the language level is not a blocker.

Breakage surface:

- Manual implementations break: the three built-ins
  (`src/middleware.rs:31`, `:158`, `:258`) and any downstream
  `impl Handler`/`impl Middleware`. Closure users are unaffected —
  the blanket impl adapts as before.
- `Handler`/`Middleware` stop being object-safe: `dyn Handler` /
  `Arc<dyn Handler>` (legal today, unused in-repo) stop compiling.
- The `#[diagnostic::on_unimplemented]` messages and trybuild
  snapshots (`tests/ui/*.stderr`) need re-pinning against new
  inference behavior.

Critical limitation: **D alone saves nothing.** If storage remains
`Arc<dyn Fn(Context) -> Pin<Box<dyn Future>>>`, the boxed future is
still allocated per request — AFIT only pays when the *caller* is
generic over the handler type, i.e. as a mechanism inside Option B.
There is a second wall: middleware takes ownership of `Next` and
recursively awaits the rest of the chain. A fully generic onion
needs `Next` generic over its continuation type (type-level layer
composition), or the continuation stays boxed (one `Box::pin` per
layer survives anyway). Heterogeneous storage forces *someone* to
box — the handler future, the next-continuation, or the route-table
entry. Option B chooses to move the heterogeneity into the app type
and pay in API breakage instead.

## Breakage summary

| Option | Public signatures changed | User code affected | Measured saving |
| --- | --- | --- | --- |
| A. Status quo | none | none | — (baseline) |
| B. Generic App/Router | `App`, `Router` types; all builders, `serve`/`listen`, test client, tower shim | every app: registration style, mounting, annotations | ~21 ns/layer |
| C. Enum-erased (internal) | none if `pub(crate)` | none | ≤ ~21 ns per built-in middleware layer; 0 for closures |
| D. AFIT/RPITIT traits | `Handler::call_handler`, `Middleware::call_middleware`, dyn-compat, diagnostics | manual trait impls only | 0 alone; enables B |

## Recommendation

**Adopt A. Do not pursue B or D now; C only opportunistically.**
The entire measured prize is ~21 ns per handler/middleware layer
(≤ 0.4% of a network round trip even with three middleware layers),
against — for B — a rewrite of registration, mounting, and the test
client, and — for D alone — breakage with zero gain. Axum pays the
same per-handler allocation today, which the parity numbers in
`docs/benchmarks.md` already reflect.

Note the timing nuance: the crate is pre-1.0 and not yet published
(version 0.1.0; release workflow is in place but the first release
is still pending, `docs/design.md` decision 2), so a breaking
redesign would be cheaper now than after 1.0. That lowers the cost
of B/D if a gate fires; it does not create a reason to fire one.

Revisit gates — reopen this RFC when any holds:

1. An idle-machine, in-process (no-network) bench exists in
   `benches/perf.rs` (issue #60 hypothesis 6) and shows the
   boxed-vs-generic delta is ≥ 10% of framework-only per-request
   time for representative 0- and 3-middleware routes, with
   non-overlapping confidence intervals.
2. An idle-machine rerun of `docs/benchmarks.md` shows a Kakuzu vs
   Axum gap beyond the 10–15% design target (`docs/design.md`
   Risks item 2) that remains attributable to dispatch after the
   other #60 hotspots are accounted for (hotspot 3 already landed
   in #61).
3. A CPU-saturation profile on an idle machine (samply/perf) shows
   `Box::pin`/allocator time at ≥ 5% of busy samples — vs the ~1%
   `box_handler` share in #60's loaded-machine profile.
4. A forcing feature arrives that already requires generic app
   types (e.g. typed extractors or composable typed middleware).
   Then implement B+D together in one breaking pre-1.0/1.0 release:
   prototype the type-level route table against `examples/hello.rs`
   and `site/` first, re-pin the trybuild diagnostics, and ship a
   migration guide alongside (style of `docs/migrations/`).

## Appendix: reproduction

Scratch bench (not committed): `/tmp/kakuzu-dispatch-bench`, with
`kakuzu = { path = "<worktree>" }` and a current-thread tokio
runtime. Legs replicate `src/handler.rs:51`-`116` shapes with a
352-byte stub context; `generic_afit` is the Option D trait sketch
above; `boxed_arc` clones the `Arc` per iteration as
`src/server.rs:263` does; `mw3_*` compose three layers over the
handler in boxed and stack forms respectively.

```sh
cd /tmp/kakuzu-dispatch-bench
cargo run --release          # stable: full leg table
cargo +1.88 check --release  # MSRV: AFIT prototype compiles
```

Related numbers: `docs/benchmarks.md` (network harness vs Axum),
issue #60 (profile, hypotheses 1–6; hotspot 3 landed via #61),
`docs/design.md` ("How handlers are stored and called").
