# Release checklist

Nothing ships until every box is checked. Publishing is a
maintainer action (crates.io token decision), not an agent default.

## Decisions still open (maintainer closes these)

- [ ] License: MIT today. Confirm MIT-only vs MIT OR Apache-2.0.
- [ ] MSRV 1.88 (in Cargo.toml, tested in CI). Confirm the floor.

## Before tagging

- [ ] CI green on main: fmt, clippy `-D warnings`, tests (stable and
      MSRV 1.88), tower-compat feature test, docs build
- [ ] `CHANGELOG.md` has an entry for the release under a versioned heading
- [ ] Benchmarks rerun and `docs/benchmarks.md` updated with method and date
- [ ] README status line and roadmap table reflect the released phase
- [ ] Examples build and run: `hello`, `fullstack`, `realtime`
- [ ] Marketing site builds: `cargo run -p kakuzu-site`
- [ ] `cargo publish --dry-run` passes for `kakuzu` and `kakuzu-macros`
      (CLI and site are `publish = false`)

## Versioning policy (pre-1.0)

- Versions are `0.x.y`. Breaking API changes may land in minor
  releases while pre-1.0; every breaking change gets a CHANGELOG
  entry saying what to change.
- Patch releases are for fixes and additive changes only.
- MSRV only moves up in minor releases, announced in the changelog.

## Publishing steps (maintainer)

1. Bump versions in `Cargo.toml` and `crates/kakuzu-macros/Cargo.toml`
   (keep them in lockstep; the core crate depends on the macros by path).
2. `cargo publish -p kakuzu-macros` first, wait for index propagation.
3. Update the core crate dependency if needed, then
   `cargo publish -p kakuzu`.
4. Tag `vX.Y.Z` and write GitHub release notes from the CHANGELOG.
5. Switch the `kakuzu new` templates from the git dependency to the
   crates.io version, and note it in the changelog.
