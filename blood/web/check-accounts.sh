#!/bin/sh
# Runs the starter app and uses it over HTTP: once as a visitor, once as an attacker.
set -eu
cd "$(dirname "$0")"
tmp=$(mktemp -d)
pid=
trap '[ -z "$pid" ] || kill "$pid" 2>/dev/null || true; rm -rf "$tmp"' EXIT
[ -n "${STARTER_BIN:-}" ] || { blood build starter.main -o "$tmp/starter" --release; STARTER_BIN="$tmp/starter"; }
base=http://localhost:8798
start() {
  (ln -sfn "$PWD/starter/public" "$tmp/public"; cd "$tmp" && PORT=8798 exec "$STARTER_BIN" 2>"$tmp/log") & pid=$!
  for _ in 1 2 3 4 5 6 7 8 9 10; do curl -sf -o /dev/null $base/ && return; sleep 0.2; done
  cat "$tmp/log"; exit 1
}
bad=0
is() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: wanted '$3', got '$2'"; bad=1; fi; }
# post PATH TOKEN DATA... -> "status location"; the new cookie lands in $tmp/cookie
post() {
  path=$1 token=$2; shift 2
  curl -s -o "$tmp/body" -D "$tmp/head" -H "Cookie: __Host-session=$token" -H "Sec-Fetch-Site: ${SITE:-same-origin}" "$@" "$base$path"
  tr -d '\r' < "$tmp/head" > "$tmp/h"
  sed -n 's/^[Ss]et-[Cc]ookie: __Host-session=\([^;]*\).*/\1/p' "$tmp/h" > "$tmp/cookie"
  echo "$(sed -n '1s/[^ ]* \([0-9]*\).*/\1/p' "$tmp/h") $(sed -n 's/^[Ll]ocation: //p' "$tmp/h")"
}
get() { curl -s -o "$tmp/body" -w '%{http_code}' -H "Cookie: __Host-session=$2" "$base$1"; }
form() { echo "--data-urlencode email=$1 --data-urlencode password=$2"; }

start
is "private page sends strangers to sign in" "$(post /account '' -X GET)" "303 /login"
is "short password refused" "$(post /signup '' $(form ada@example.com short))" "303 /signup?problem=short"
is "sign up" "$(post /signup '' $(form ada@example.com correct-horse-battery))" "303 /account"
one=$(cat "$tmp/cookie")
is "cookie flags" "$(sed -n 's/^[Ss]et-[Cc]ookie: [^;]*; //p' "$tmp/h")" "Path=/; Max-Age=2592000; Secure; HttpOnly; SameSite=Lax"
is "private page opens" "$(get /account "$one")" 200
is "page names the user" "$(grep -c "ada@example.com" "$tmp/body")" 1
is "private page is not cached" "$(curl -s -D - -o /dev/null -H "Cookie: __Host-session=$one" $base/account | tr -d '\r' | grep -ic '^cache-control: no-store')" 1
is "made-up session refused" "$(get /account AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA)" 303
is "same email again" "$(post /signup '' $(form ADA@example.com correct-horse-battery))" "303 /signup?problem=taken"
is "SQL in the email" "$(post /login '' --data-urlencode "email=x'or'1'='1@a.b" --data-urlencode password=correct-horse-battery)" "303 /login?problem=wrong"
is "form from another site" "$(SITE=cross-site post /signout "$one" -d '')" "403 "
is "still signed in after it" "$(get /account "$one")" 200
is "old browser, foreign origin" "$(curl -s -o /dev/null -w '%{http_code}' -H 'Origin: https://evil.example' -d '' $base/signout)" 403
is "a link cannot sign out" "$(get /signout "$one")" 405
is "wrong password" "$(post /login '' $(form ada@example.com wrong-horse-battery))" "303 /login?problem=wrong"
is "sign in on a second device" "$(post /login '' $(form ada@example.com correct-horse-battery))" "303 /account"
two=$(cat "$tmp/cookie")
is "change password" "$(post /account "$two" --data-urlencode current=correct-horse-battery --data-urlencode next=brand-new-battery)" "303 /account"
three=$(cat "$tmp/cookie")
is "other device signed out" "$(get /account "$one")" 303
is "old session replaced" "$(get /account "$two")" 303
kill "$pid"; wait "$pid" 2>/dev/null || true
start
is "session survives a restart" "$(get /account "$three")" 200
is "sign out" "$(post /signout "$three" -d '')" "303 /"
is "signed-out session is dead" "$(get /account "$three")" 303
for _ in 1 2 3 4 5 6 7 8 9 10; do post /login '' $(form ada@example.com wrong-horse-battery) > "$tmp/last"; done
is "guessing is stopped" "$(cat "$tmp/last")" "303 /login?problem=wait"
is "even with the right password" "$(post /login '' $(form ada@example.com brand-new-battery))" "303 /login?problem=wait"
is "database holds no password or session" "$(cat "$tmp"/app.db* | grep -acE "battery|$three" || true)" 0
is "database is private to its owner" "$(ls -l "$tmp"/app.db* | cut -c1-10 | sort -u)" "-rw-------"
is "nothing logged" "$(grep -vc 'http://localhost' "$tmp/log" || true)" 0
exit $bad
