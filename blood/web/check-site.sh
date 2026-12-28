#!/bin/sh
# Builds the site and checks that what is committed is what Kakuzu renders:
# blood/web/site/dist must match a fresh export, and vercel.json must send the same headers.
# Pass --write to refresh dist.
set -eu
cd "$(dirname "$0")"
root=$(cd ../.. && pwd)
tmp=$(mktemp -d)
pid=
trap '[ -z "$pid" ] || kill "$pid" 2>/dev/null || true; rm -rf "$tmp"' EXIT

blood build site.main -o "$tmp/site" --release
cd site
"$tmp/site" export "$tmp/dist"
if [ "${1:-}" = "--write" ]; then
  rm -rf dist
  cp -R "$tmp/dist" dist
fi
diff -r "$tmp/dist" dist || { echo "dist is stale: run blood/web/check-site.sh --write"; exit 1; }

PORT=8797 "$tmp/site" 2>/dev/null &
pid=$!
for _ in 1 2 3 4 5 6 7 8 9 10; do curl -sf -o /dev/null http://localhost:8797/ && break; sleep 0.2; done
curl -sf -D "$tmp/headers" -o /dev/null http://localhost:8797/
tr -d '\r' < "$tmp/headers" | grep -E '^(Content-Security|X-Content|Referrer|Cross-Origin|Permissions)' | sort > "$tmp/served"
jq -r '.headers[0].headers[] | "\(.key): \(.value)"' "$root/vercel.json" | sort > "$tmp/hosted"
diff "$tmp/served" "$tmp/hosted" || { echo "vercel.json headers differ from the ones Kakuzu sends"; exit 1; }
echo "site: dist and headers match"
