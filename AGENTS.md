# kakuzu — agent rules (workspace stub, 2026-12-13)

Fullstack Rust web framework. Constraints from `docs/design.md`: edition
2024, stable toolchain only, MSRV 1.88, `#![forbid(unsafe_code)]` in core,
no async-trait/logging in core; Tower only behind the optional,
default-off `tower-compat` feature.

## Verify
- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- Docs: `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`
- Run: `cargo run --example hello`

## Rules
- Branch off `main` + PR (don't commit to `main` unasked, and not to
  merged phase branches such as `phase-1-core`). Design decisions
  flagged "confirm in review" in `docs/design.md`/README (license,
  MSRV) stay open until the maintainer closes them. New public APIs
  follow the roadmap phases in README.
