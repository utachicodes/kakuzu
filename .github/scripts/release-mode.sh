#!/usr/bin/env bash
# Decide what a Release run may do. Used by .github/workflows/release.yml
# and tested by tests/release_mode.rs.
#
# Reads:  EVENT_NAME, REF, REF_TYPE, REF_NAME, INPUT_DRY_RUN, INPUT_TAG
# Prints: dry_run=<true|false> and tag=<vX.Y.Z or empty>
#
# A real publish (dry_run=false) is allowed only for
#   - a push of a v* tag, or
#   - a manual dispatch from main that names the tag to publish.
set -euo pipefail

fail() {
  echo "::error::$1" >&2
  exit 1
}

check_tag() {
  local pattern='^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$'
  [[ "$1" =~ $pattern ]] || fail "'$1' is not a release tag (expected vX.Y.Z)"
}

case "${EVENT_NAME:-}" in
  push)
    [ "${REF_TYPE:-}" = "tag" ] || fail "only tag pushes may release"
    tag="${REF_NAME:-}"
    check_tag "$tag"
    dry_run=false
    ;;
  workflow_dispatch)
    dry_run="${INPUT_DRY_RUN:-true}"
    case "$dry_run" in
      true | false) ;;
      *) fail "dry_run must be true or false, got '$dry_run'" ;;
    esac
    tag="${INPUT_TAG:-}"
    if [ "$dry_run" = "false" ]; then
      [ "${REF:-}" = "refs/heads/main" ] ||
        fail "a real publish must be dispatched from main"
      [ -n "$tag" ] ||
        fail "a real publish needs the tag input, e.g. tag=v0.1.0"
    elif [ -z "$tag" ] && [ "${REF_TYPE:-}" = "tag" ]; then
      tag="${REF_NAME:-}"
    fi
    if [ -n "$tag" ]; then
      check_tag "$tag"
    fi
    ;;
  *)
    fail "unsupported event '${EVENT_NAME:-}'"
    ;;
esac

echo "dry_run=$dry_run"
echo "tag=$tag"
