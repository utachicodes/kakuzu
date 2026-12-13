# kakuzu — agent rules (workspace stub, 2026-12-13)

Fullstack Rust web framework. Constraints from `docs/design.md`: edition
2024, stable toolchain only, MSRV 1.88, `#![forbid(unsafe_code)]` in core,
no async-trait/logging/Tower in core.

## Verify
- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- Docs: `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`
- Run: `cargo run --example hello`

## Rules
- Branch + PR (currently `phase-1-core` carries Phase 1; don't commit to it
  unasked). Design decisions flagged "confirm in review" in
  `docs/design.md`/README (license, MSRV) stay open until the maintainer
  closes them. New public APIs follow the roadmap phases in README.
