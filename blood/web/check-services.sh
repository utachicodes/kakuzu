#!/bin/sh
# Signs in with stand-ins for GitHub and Google: once as people do, then as an attacker would.
set -eu
cd "$(dirname "$0")"
here=$PWD
tmp=$(mktemp -d)
app= far=
stop() { [ -z "$app" ] || { kill "$app" 2>/dev/null || true; wait "$app" 2>/dev/null || true; }; app=; }
trap 'stop; [ -z "$far" ] || kill "$far" 2>/dev/null || true; rm -rf "$tmp"' EXIT
# The starter with the services turned on, in a copy.
if [ -z "${SERVICES_BIN:-}" ]; then
  # Blood keeps its work for each folder, so CI names one that stays the same.
  src=${SERVICES_SRC:-$tmp/src}
  mkdir "$src"
  cp -R kakuzu starter hello site workspace.blood package.lock "$src/"
  sed 's|// app.sign_in_with(.GitHub, "/account")|app.sign_in_with(.GitHub, "/account"); app.sign_in_with(.Google, "/account")|' starter/src/main.blood > "$src/starter/src/main.blood"
  (cd "$src" && blood build starter.main -o "$tmp/starter" --release)
  SERVICES_BIN="$tmp/starter"
fi
port=${CHECK_PORT:-8796}
other=$((port - 100))
base=http://localhost:$port
bad=0
is() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: wanted '$3', got '$2'"; bad=1; fi; }
ln -sfn "$here/starter/public" "$tmp/public"
ec="-newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes"
openssl req -x509 $ec -days 2 -keyout "$tmp/ca.key" -out "$tmp/ca" -subj /CN=test-ca -addext basicConstraints=critical,CA:TRUE -addext keyUsage=critical,keyCertSign 2>/dev/null
printf 'subjectAltName=DNS:localhost\nbasicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=serverAuth\n' > "$tmp/ext"
openssl req $ec -keyout "$tmp/key" -out "$tmp/csr" -subj /CN=localhost 2>/dev/null
openssl x509 -req -in "$tmp/csr" -CA "$tmp/ca" -CAkey "$tmp/ca.key" -CAcreateserial -days 2 -extfile "$tmp/ext" -out "$tmp/cert" 2>/dev/null
mode() { printf %s "$1" > "$tmp/box/mode"; }
who() { printf '%s %s' "$1" "$2" > "$tmp/box/who"; }
mkdir "$tmp/box"; mode good; who 7 ada@example.com
python3 -I "$here/check-services.py" $other "$tmp/box" "$tmp/cert" "$tmp/key" 2>"$tmp/far" & far=$!
for _ in $(seq 50); do [ -e "$tmp/box/ready" ] && break; sleep 0.1; done
start() {
  (cd "$tmp" && exec env PORT=$port "$@" "$SERVICES_BIN" 2>"$tmp/log") & app=$!
  for _ in $(seq 50); do curl -sf -o /dev/null $base/ && return; sleep 0.2; done
  echo "FAIL the app did not start"; cat "$tmp/log"; exit 1
}
KEYS="GITHUB_ID=app-id GITHUB_URL=https://localhost:$other GOOGLE_ID=app-id GOOGLE_URL=https://localhost:$other"
# go URL SESSION AWAY [curl options]: "status location". Cookies it sets land in $tmp/session and $tmp/away.
go() {
  url=$1 session=$2 away=$3; shift 3
  curl -s --max-time 20 -o /dev/null -D "$tmp/head" -H "Cookie: __Host-session=$session; __Host-away=$away" "$@" "$url"
  tr -d '\r' < "$tmp/head" > "$tmp/h"
  for c in session away; do sed -n "s/^[Ss]et-[Cc]ookie: __Host-$c=\([^;]*\).*/\1/p" "$tmp/h" > "$tmp/$c"; done
  echo "$(sed -n '1s/[^ ]* \([0-9]*\).*/\1/p' "$tmp/h") $(sed -n 's/^[Ll]ocation: //p' "$tmp/h")"
}
# out SERVICE [SESSION]: leaves, asks the service, and gives the address people come back to.
out() { go "$base/sign-in-with/$1" "${2:-}" '' > "$tmp/gone"; curl -s --cacert "$tmp/ca" -o /dev/null -w '%{redirect_url}' "$(cut -d' ' -f2- "$tmp/gone")"; }
page() { curl -s --max-time 5 -o "$tmp/body" -w '%{http_code}' -H "Cookie: __Host-session=$2" "$base$1"; }
post() { path=$1 session=$2; shift 2; go "$base$path" "$session" '' -H 'Sec-Fetch-Site: same-origin' "$@"; }

start
is "without keys it is off" "$(go $base/sign-in-with/github '' '')" "303 /login?problem=away"
is "and the terminal says how to turn it on" "$(grep -c 'Set GITHUB_ID and GITHUB_SECRET' "$tmp/log")" 1
stop
is "half a key stops the app" "$(cd "$tmp"; PORT=$port GITHUB_ID=x "$SERVICES_BIN" 2>&1 | grep -c 'set both GITHUB_ID and GITHUB_SECRET')" 1
is "so does an address without encryption" "$(cd "$tmp"; PORT=$port GITHUB_ID=x GITHUB_SECRET=y GITHUB_URL=http://x.y "$SERVICES_BIN" 2>&1 | grep -c 'GITHUB_URL is not right')" 1

start $KEYS SIGN_IN_CA="$tmp/ca" "GITHUB_SECRET=app secret&" "GOOGLE_SECRET=app secret&"
back=$(out github); away=$(cat "$tmp/away")
is "the secret never goes to the browser" "$(grep -c 'app.secret' "$tmp/h" "$tmp/gone" | cut -d: -f2 | tr '\n' ' ')" "0 0 "
is "the cookie is for this site only" "$(grep -c '__Host-away=.*Secure; HttpOnly; SameSite=Lax' "$tmp/h")" 1
is "another browser cannot finish it" "$(go "$back" '' '')" "303 /login?problem=away"
is "nor one that left on its own" "$(out github > /dev/null; go "$back" '' "$(cat "$tmp/away")")" "303 /login?problem=away"
is "nor can it finish at the other service" "$(go "$(echo "$back" | sed 's|/github/|/google/|')" '' "$away")" "303 /login?problem=away"
is "a changed state is refused" "$(go "$(echo "$back" | sed 's/state=./state=~/')" '' "$away")" "303 /login?problem=away"
is "the service was not asked for any of these" "$(grep -c POST "$tmp/box/log" || true)" 0
is "saying no over there" "$(go "$base/sign-in-with/github/back?error=access_denied" '' "$away")" "303 /login?problem=away"
is "coming back signs in" "$(go "$back" '' "$away")" "303 /account"
ada=$(cat "$tmp/session")
is "to an account of their own" "$(page /account "$ada") $(grep -c ada@example.com "$tmp/body")" "200 1"
is "a used code signs nobody in" "$(go "$back" '' "$away") $(cat "$tmp/session")" "303 /login?problem=away "
is "a made-up code neither" "$(go "$(echo "$back" | sed 's/code=[^&]*/code=x/')" '' "$away")" "303 /login?problem=away"
is "another site cannot start it" "$(go $base/sign-in-with/github "$ada" '' -H 'Sec-Fetch-Site: cross-site')" "403 "
is "only a link can" "$(post /sign-in-with/github '' -d '' | cut -c1-3)" 405
is "a service nobody named" "$(go $base/sign-in-with/myspace '' '') $(go $base/sign-in-with/myspace/back '' '')" "404  404 "

who 7 moved@example.com; mode chunked
is "a new address there is still the same person" "$(go "$(out github)" '' "$(cat "$tmp/away")"; page /account "$(cat "$tmp/session")"; grep -c ada@example.com "$tmp/body")" "303 /account
2001"
who 99 ada@example.com; mode good
is "Google with the same address joins that account" "$(go "$(out google)" '' "$(cat "$tmp/away")"; page /account "$(cat "$tmp/session")"; grep -c ada@example.com "$tmp/body")" "303 /account
2001"
is "and the owner is told" "$(sleep 0.6; grep -c 'Subject: Google can now open your account' "$tmp/log")" 1
mode wrong-nonce
is "an answer to someone else's sign-in" "$(go "$(out google)" '' "$(cat "$tmp/away")")" "303 /login?problem=away"
mode unverified; who 8 ada@example.com
is "an address the service did not check" "$(go "$(out github)" '' "$(cat "$tmp/away")") $(go "$(out google)" '' "$(cat "$tmp/away")")" "303 /login?problem=no-address 303 /login?problem=no-address"
mode garbage
is "an answer that makes no sense" "$(go "$(out github)" '' "$(cat "$tmp/away")")" "303 /login?problem=away"

mode good; who 20 bo@example.com
post /signup '' --data-urlencode email=bo@example.com --data-urlencode password=strangers-battery > /dev/null; stranger=$(cat "$tmp/session")
is "an account a stranger made with your address stays shut" "$(go "$(out github)" '' "$(cat "$tmp/away")")" "303 /login?problem=known"
is "signed in, it connects" "$(go "$(out github "$stranger")" "$stranger" "$(cat "$tmp/away")")" "303 /account"
who 7 ada@example.com
is "but not what opens another account" "$(go "$(out github "$stranger")" "$stranger" "$(cat "$tmp/away")")" "303 /account?problem=theirs"

mode slow; slow=$(out github); left=$(cat "$tmp/away")
go "$slow" '' "$left" > "$tmp/late" & waits=$!
sleep 0.5
is "pages do not wait for a slow service" "$(for _ in 1 2 3 4 5; do curl -s -o /dev/null -w '%{time_total}\n' $base/login; done | sort -n | tail -1 | awk '{print ($1 < 0.1)}')" 1
is "nor do passwords" "$(curl -s -o /dev/null -w '%{time_total} %{http_code}' -H 'Sec-Fetch-Site: same-origin' -d email=bo@example.com -d password=strangers-battery $base/login | awk '{print ($1 < 2), $2}')" "1 303"
wait $waits
is "and it still signs in" "$(cat "$tmp/late")" "303 /account"
is "no secret is logged" "$(grep -cE 'app secret|key-1|code%20' "$tmp/log" || true)" 0
mode good; stop

start $KEYS GITHUB_SECRET=x GOOGLE_SECRET=x
is "a certificate nobody vouches for gets no secret" "$(go "$(out github)" '' "$(cat "$tmp/away")"; grep -c 'no safe line to localhost' "$tmp/log")" "303 /login?problem=away
1"
kill "$far"; wait "$far" 2>/dev/null || true; far=
is "a service that is away" "$(go "$base/sign-in-with/github" '' '' >/dev/null; s=$(sed -n 's/.*state=\([^&]*\).*/\1/p' "$tmp/h" | head -1); go "$base/sign-in-with/github/back?code=x&state=$s" '' "$(cat "$tmp/away")"; grep -c 'cannot reach localhost' "$tmp/log")" "303 /login?problem=away
1"
is "check knows the links" "$(cd "$tmp" && "$SERVICES_BIN" check 2>&1 | tail -1)" "Every page is fine."
exit $bad
