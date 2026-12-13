# Release checklist

Nothing ships until every box is checked. Publishing is a
maintainer action (crates.io token decision), not an agent default.

## Decisions still open (maintainer closes these)

- [ ] License: MIT today. Confirm MIT-only vs MIT OR Apache-2.0.
- [ ] MSRV 1.88 (in Cargo.toml, tested in CI). Confirm the floor.
- [ ] Maintainer adds the crates.io token as the repository Actions
      secret `CARGO_REGISTRY_TOKEN` (Settings > Secrets and variables >
      Actions). The release workflow references it by name only; never
      commit the token itself. Dry runs do not need it.

## Release workflow (automated)

- [x] `.github/workflows/release.yml` exists: triggers on `v*` tag
      pushes and manual `workflow_dispatch` (`dry_run` input, default
      `true`). Permissions are `contents: read` only (crates.io uses
      the token secret, not OIDC).
- [x] On a tag, the workflow fails unless the tag version matches the
      `kakuzu` and `kakuzu-macros` versions in Cargo.toml (lockstep).
- [x] The tagged commit must pass the ci.yml gates on stable and the
      MSRV 1.88 toolchain (fmt, clippy `-D warnings`, tests,
      tower-compat feature test, docs). On the MSRV leg trybuild
      snapshots are skipped, as in ci.yml.
- [x] `dry_run=true` dispatches run `cargo publish --dry-run` for
      `kakuzu-macros`, then `kakuzu` (CLI and site are
      `publish = false`).
- [x] Real publishing runs only on a `v*` tag push (effective
      `dry_run=false`): `cargo publish -p kakuzu-macros` first, then
      `cargo publish -p kakuzu`, using `CARGO_REGISTRY_TOKEN`. A
      dispatch with `dry_run=false` is refused rather than publishing.

## Before tagging

- [ ] CI green on main: fmt, clippy `-D warnings`, tests (stable and
      MSRV 1.88), tower-compat feature test, docs build
- [ ] `CHANGELOG.md` has an entry for the release under a versioned heading
- [ ] Benchmarks rerun and `docs/benchmarks.md` updated with method and date
- [ ] README status line and roadmap table reflect the released phase
- [ ] Examples build and run: `hello`, `fullstack`, `realtime`
- [ ] Marketing site builds: `cargo run -p kakuzu-site`
- [ ] `cargo publish --dry-run` passes for `kakuzu` and `kakuzu-macros`
      (CLI and site are `publish = false`) — run the Release workflow
      dispatch with `dry_run=true` (default) to rehearse this

## Versioning policy (pre-1.0)

- Versions are `0.x.y`. Breaking API changes may land in minor
  releases while pre-1.0; every breaking change gets a CHANGELOG
  entry saying what to change.
- Patch releases are for fixes and additive changes only.
- MSRV only moves up in minor releases, announced in the changelog.

## Publishing steps (maintainer)

1. Close the owner decisions above (license, MSRV floor) and confirm
   the `CARGO_REGISTRY_TOKEN` secret is set.
2. Bump versions in `Cargo.toml` and `crates/kakuzu-macros/Cargo.toml`
   (keep them in lockstep; the core crate depends on the macros by path).
3. Rehearse: run the Release workflow manually with `dry_run=true`
   (the default). The `kakuzu-macros` dry-run must pass; on the
   first-ever release the `kakuzu` dry-run is expected to stop with
   "no matching package named `kakuzu-macros` found" until
   `kakuzu-macros` has really been published.
4. Tag `vX.Y.Z`. The workflow verifies the tag matches the Cargo.toml
   versions, re-runs the gates, then publishes `kakuzu-macros` and
   `kakuzu` to crates.io in that order. (Manual fallback, if ever
   needed: `cargo publish -p kakuzu-macros`, wait for index
   propagation, update the core crate dependency if needed, then
   `cargo publish -p kakuzu`.)
5. Write GitHub release notes from the CHANGELOG.
6. Switch the `kakuzu new` templates from the git dependency to the
   crates.io version, and note it in the changelog.
