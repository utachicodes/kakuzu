#!/usr/bin/env bash
# Pin the commit a Release run builds. Used by .github/workflows/release.yml
# after release-mode.sh, and tested by tests/release_mode.rs.
#
# Reads:  EVENT_NAME, DRY_RUN, TAG
# Prints: sha=<commit>
#
# A dispatched real publish must release a commit that is on main: a tag
# alone can point anywhere, including an unmerged branch.
set -euo pipefail

if [ -n "${TAG:-}" ]; then
  sha="$(git rev-parse --verify "refs/tags/$TAG^{commit}")"
else
  sha="$(git rev-parse HEAD)"
fi

if [ "${EVENT_NAME:-}" = "workflow_dispatch" ] && [ "${DRY_RUN:-true}" = "false" ]; then
  if ! git merge-base --is-ancestor "$sha" refs/remotes/origin/main; then
    echo "::error::$TAG is not on main; only commits on main may be published" >&2
    exit 1
  fi
fi

echo "sha=$sha"
