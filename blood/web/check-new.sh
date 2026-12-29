#!/bin/sh
# Makes an app the way a newcomer would, from this commit, then tests, builds and attacks it.
set -eu
cd "$(dirname "$0")"
here=$PWD
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export KAKUZU_REPO="$(cd ../.. && pwd)" KAKUZU_REF=HEAD
cd "$tmp"
for name in "" "My App" "../up" "9lives" "a--b" "a;b" "http"; do
  if "$here/site/public/new.sh" "$name" 2>/dev/null; then echo "FAIL the name '$name' was accepted"; exit 1; fi
done
[ -z "$(ls -A)" ] || { echo "FAIL a refused name left files behind"; exit 1; }
"$here/site/public/new.sh" my-app
if "$here/site/public/new.sh" my-app 2>/dev/null; then echo "FAIL an existing folder was overwritten"; exit 1; fi
cd my-app
if grep -rn starter . ; then echo "FAIL the template's name is still in the app"; exit 1; fi
blood test
blood build -o "$tmp/app" --release
# At the same time: each has its own server, port and database. Both finish before either one's failure counts.
port=${CHECK_PORT:-8798}
CHECK_PORT=$((port - 1)) STARTER_BIN="$tmp/app" "$here/check-mail.sh" > "$tmp/mail.log" 2>&1 & mail=$!
bad=0
CHECK_PORT=$port STARTER_BIN="$tmp/app" "$here/check-accounts.sh" || bad=1
wait $mail || bad=1
cat "$tmp/mail.log"
exit $bad
