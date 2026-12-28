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

- [x] `.github/workflows/release.yml` exists: runs on manual
      `workflow_dispatch` (`dry_run` input, default `true`; `tag`
      input) and on `v*` tags pushed by a person. Permissions are
      `contents: read` only (crates.io uses the token secret, not
      OIDC).
- [x] A real publish needs either a person's `v*` tag push, or a
      dispatch from `main` with `dry_run=false` and a `tag` whose commit
      is on `main`. The rules are in `.github/scripts/release-mode.sh`
      and `release-pin.sh`, tested by `tests/release_mode.rs`.
- [x] The tag version must match the `kakuzu` and `kakuzu-macros`
      versions in Cargo.toml (lockstep).
- [x] The released commit must pass the ci.yml gates on stable and the
      MSRV 1.88 toolchain (fmt, clippy `-D warnings`, tests,
      tower-compat feature test, docs). On the MSRV leg trybuild
      snapshots are skipped, as in ci.yml.
- [x] Dry runs cover `kakuzu-macros` and `kakuzu` in one command (CLI
      and site are `publish = false`); real runs publish
      `kakuzu-macros` first, then `kakuzu`.

**Tags made by `auto-tag.yml` do not publish anything.** GitHub does
not start a workflow for a tag pushed with `GITHUB_TOKEN`. That is why
`v0.1.0` is tagged but not on crates.io (checked 2026-12-28).
See the note under the publishing steps before releasing it.

## Before tagging

- [ ] CI green on main: fmt, clippy `-D warnings`, tests (stable and
      MSRV 1.88), tower-compat feature test, docs build
- [ ] `CHANGELOG.md` has an entry for the release under a versioned heading
- [ ] Benchmarks rerun and `docs/benchmarks.md` updated with method and date
- [ ] README status line and roadmap table reflect the released phase
- [ ] Examples build and run: `hello`, `fullstack`, `realtime`
- [ ] Marketing site builds: `cargo run -p kakuzu-site`
- [ ] `cargo publish --dry-run -p kakuzu-macros -p kakuzu` passes (or
      run the Release workflow with `dry_run=true`, the default)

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
   (keep them in lockstep, including the `kakuzu-macros` dependency
   version in the root manifest).
3. Rehearse: run the Release workflow manually with `dry_run=true`
   (the default).
4. Merge to `main`; `auto-tag.yml` pushes `vX.Y.Z`. Then publish:

   ```sh
   gh workflow run release.yml -f tag=vX.Y.Z -f dry_run=false
   ```

   If `kakuzu-macros` publishes but `kakuzu` fails, rerunning stops at
   the already-published macros crate; finish with
   `cargo publish -p kakuzu` from a checkout of the tag.

   Do not publish the existing `v0.1.0` tag: its tree fails the MSRV
   1.88 gate on a fresh dependency resolve (checked 2026-12-28), so the
   workflow would stop there. Release `0.1.1` or later.
5. Write GitHub release notes from the CHANGELOG.
6. Switch the `kakuzu new` templates from the git dependency to the
   crates.io version, and note it in the changelog.
