# Client islands spike (Phase 5)

Question: how do interactive components ship browser code, without
giving up the server-rendered default?

## Options considered

1. **Rust to WebAssembly, no framework.** Components compiled to a
   wasm32 target with hand-written DOM bindings. One language, but
   users need the wasm target installed, and every island pays the
   wasm runtime plus glue code. Not prototyped in this spike: the
   wasm32 target is not installed in the dev environment, and
   installing toolchains to measure a floor we will not ship first
   was judged worse than measuring the option we ship.
2. **Rust to WebAssembly via an existing frontend framework**
   (Leptos or Dioxus). Real signals and reactivity, at the cost of
   a large dependency tree, a second mental model inside Kakuzu,
   and framework-sized payloads for every island. Also not
   prototyped, for the same toolchain reason, and because adopting
   a framework is the decision this spike exists to defer safely.
3. **Generated JavaScript for narrow islands.** The server renders
   the component inert; a small static script wires the interactive
   bits. Measured: `src/islands.js` is 674 bytes (399 gzipped) at
   the time of writing, and pages without islands ship none of it.

## Decision

Option 3 ships now, scoped narrowly: [`Counter`] renders on the
server with buttons that do nothing until `islands_script()` is
included, then the script wires `[data-counter-delta]` buttons.
The component API (props in, server render out, no-JS fallback) is
the same surface a future Wasm option would use, so this does not
paint the API into a corner.

Revisit when a component needs real client state (lists, forms
with live validation, charts). At that point run the Wasm
prototype with measured bundle and dev-loop numbers and decide
with data. Known limitation of the JS option: `islands.js` is
compiled into the binary with `include_str!`, and `kakuzu dev`
watches `.rs` files, so editing the script needs a normal rebuild
cycle, not a hot reload.
