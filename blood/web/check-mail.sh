#!/bin/sh
# Runs the starter app against mail servers that behave well, badly and not at all.
set -eu
cd "$(dirname "$0")"
here=$PWD
tmp=$(mktemp -d)
app= mail=
stop() { for p in "$app" "$mail"; do [ -z "$p" ] || { kill "$p" 2>/dev/null || true; wait "$p" 2>/dev/null || true; }; done; app= mail=; }
trap 'stop; rm -rf "$tmp"' EXIT
[ -n "${STARTER_BIN:-}" ] || { blood build starter.main -o "$tmp/starter" --release; STARTER_BIN="$tmp/starter"; }
port=${CHECK_PORT:-8797}
smtp=$((port - 100))
base=http://localhost:$port
bad=0
is() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: wanted '$3', got '$2'"; bad=1; fi; }
has() { if grep -qF -- "$3" "$2"; then echo "ok   $1"; else echo "FAIL $1: no '$3' in:"; cat "$2"; bad=1; fi; }
ln -sfn "$here/starter/public" "$tmp/public"
# A certificate authority of our own, and a certificate from it. Then one that nobody vouches for.
ec="-newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes"
openssl req -x509 $ec -days 2 -keyout "$tmp/ca.key" -out "$tmp/ca" -subj /CN=test-ca -addext basicConstraints=critical,CA:TRUE -addext keyUsage=critical,keyCertSign 2>/dev/null
printf 'subjectAltName=DNS:localhost\nbasicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=serverAuth\n' > "$tmp/ext"
openssl req $ec -keyout "$tmp/good.key" -out "$tmp/csr" -subj /CN=localhost 2>/dev/null
openssl x509 -req -in "$tmp/csr" -CA "$tmp/ca" -CAkey "$tmp/ca.key" -CAcreateserial -days 2 -extfile "$tmp/ext" -out "$tmp/good" 2>/dev/null
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 2 -keyout "$tmp/key" -out "$tmp/cert" -subj /CN=localhost -addext subjectAltName=DNS:localhost 2>/dev/null

# app [NAME=VALUE...]: starts it in $tmp, keeping the database
app() {
  (cd "$tmp" && exec env PORT=$port "$@" "$STARTER_BIN" 2>"$tmp/log") & app=$!
  for _ in $(seq 50); do curl -sf -o /dev/null $base/ && return; sleep 0.2; done
  echo "FAIL the app did not start"; cat "$tmp/log"; exit 1
}
# server MODE [CERT KEY]
server() {
  rm -rf "$tmp/mail"; mkdir "$tmp/mail"
  python3 -I "$here/check-mail.py" $smtp "$tmp/mail" "$@" & mail=$!
  for _ in $(seq 50); do [ -e "$tmp/mail/ready" ] && return; sleep 0.1; done
  echo "FAIL the mail server did not start"; exit 1
}
# A live page never ends, so nothing waits longer than ten seconds.
post() { curl -s --max-time 10 -o /dev/null -w '%{http_code}' -H "Cookie: __Host-session=$who" -H 'Sec-Fetch-Site: same-origin' -D "$tmp/head" "$@"; }
note() { post --data-urlencode "title=$1" --data-urlencode "body=$2" $base/notes; }
wait_for() { for _ in $(seq "${3:-40}"); do grep -qF -- "$2" "$1" 2>/dev/null && return; sleep 0.1; done; echo "FAIL '$2' never came in:"; cat "$1"; bad=1; }
FROM="MAIL_FROM=Notes <notes@example.com>"
export SITE_URL=https://notes.example.com

app
who=
post --data-urlencode email=ada@example.com --data-urlencode password=correct-horse-battery $base/signup >/dev/null
who=$(tr -d '\r' < "$tmp/head" | sed -n 's/^[Ss]et-[Cc]ookie: __Host-session=\([^;]*\).*/\1/p')
wait_for "$tmp/log" "/confirm?link="
link=$(sed -n 's|^  https://notes.example.com/confirm?link=||p' "$tmp/log")
is "an address nobody confirmed gets no letter" "$(post -d '' $base/mail/1; grep -c '^[Ll]ocation: /confirm' "$tmp/head")" 3031
post -d '' "$base/confirm?link=$link" >/dev/null
note "Héllo" "one
.
MAIL FROM:<x@y.z>
two" >/dev/null
is "ask for a letter" "$(post -d '' $base/mail/1)" 303
wait_for "$tmp/log" "Subject: Your note: Héllo"
has "without a server it is printed" "$tmp/log" "SMTP_URL is not set, so mail is shown here and not sent"
is "a link cannot send one" "$(post -X GET $base/mail/1)" 405
is "nor can a note that is not there" "$(post -d '' $base/mail/9)" 404
stop

server plain
app SMTP_URL=smtp://ada:p%40ss@localhost:$smtp "$FROM"
post -d '' $base/mail/1 >/dev/null
wait_for "$tmp/mail/log" letter
has "it signs in" "$tmp/mail/log" "signed in b'\\x00ada\\x00p@ss'"
python3 -I - "$tmp/mail/0.eml" > "$tmp/read" <<'P'
import email, email.policy, sys
sender, to, rest = open(sys.argv[1]).read().split("\n", 2)
m = email.message_from_string(rest, policy=email.policy.default)
print(sender, to, m["from"], m["to"], m["subject"], len(m.keys()), m.defects, m.get_content() == "one\n.\nMAIL FROM:<x@y.z>\ntwo", sep="\n")
P
is "Python reads the same letter" "$(cat "$tmp/read")" "MAIL FROM:<notes@example.com>
RCPT TO:<ada@example.com>
Notes <notes@example.com>
ada@example.com
Your note: Héllo
9
[]
True"
sleep 1
is "and gets it once" "$(ls "$tmp/mail" | grep -c eml)" 1
stop

app SMTP_URL=smtp://localhost:$smtp "$FROM"
post -d '' $base/mail/1 >/dev/null
wait_for "$tmp/log" "waits 1 minute: cannot reach localhost on port $smtp"
has "a server that is away means later" "$tmp/log" "letter 4 waits"
kill -9 "$app"; wait "$app" 2>/dev/null || true; app=
server plain
sqlite3 "$tmp/app.db" "update kakuzu_mail set due = 0" 2>/dev/null || python3 -I -c "import sqlite3,sys; d=sqlite3.connect(sys.argv[1]); d.execute('update kakuzu_mail set due = 0'); d.commit()" "$tmp/app.db"
app SMTP_URL=smtp://localhost:$smtp "$FROM"
wait_for "$tmp/mail/log" letter
is "the letter survives a killed app" "$(ls "$tmp/mail" | grep -c eml)" 1
stop

server plain
app SMTP_URL=smtp://localhost:$smtp "$FROM"
post --data-urlencode email=ada@example.com $base/forgot >/dev/null
wait_for "$tmp/mail/log" letter
has "a reset link starts with the site's address" "$tmp/mail/0.eml" "https://notes.example.com/reset?link=3D"
stop

server refuse
app SMTP_URL=smtp://localhost:$smtp "$FROM"
post -d '' $base/mail/1 >/dev/null
wait_for "$tmp/log" "was given up: the mail server said 550 no such person"
has "an address that does not exist is given up" "$tmp/log" "given up"
stop
server busy
app SMTP_URL=smtp://localhost:$smtp "$FROM"
post -d '' $base/mail/1 >/dev/null
wait_for "$tmp/log" "waits 1 minute: the mail server said 451 try later"
stop

server tls "$tmp/good" "$tmp/good.key"
app SMTP_URL=smtps://ada:pw@localhost:$smtp "$FROM" SMTP_CA="$tmp/ca"
is "a long note" "$(note "Long" "$(seq 500)")" 303
post -d '' $base/mail/2 >/dev/null
wait_for "$tmp/mail/log" letter
has "over TLS 1.3" "$tmp/mail/log" "locked TLSv1.3"
is "all of a long one arrives" "$(sed '1,/^$/d' "$tmp/mail/0.eml" | cksum)" "$(printf %s "$(seq 500)" | cksum)"
stop

server starttls "$tmp/good" "$tmp/good.key"
# "localhost." is this computer too, but Kakuzu does not count it as here, so the line must be made safe.
far=smtp://ada:pw@localhost.:$smtp
app SMTP_URL=$far "$FROM" SMTP_CA="$tmp/ca"
post -d '' $base/mail/1 >/dev/null
wait_for "$tmp/mail/log" letter
has "an open line is made safe before signing in" "$tmp/mail/log" "signed in b'\\x00ada\\x00pw' safe=True"
stop

server no-starttls
app SMTP_URL=$far "$FROM" SMTP_CA="$tmp/ca"
post -d '' $base/mail/1 >/dev/null
wait_for "$tmp/log" "does not offer encryption"
is "hiding the offer gets no password" "$(grep -c 'signed in' "$tmp/mail/log" || true)" 0
stop

server early "$tmp/good" "$tmp/good.key"
app SMTP_URL=$far "$FROM" SMTP_CA="$tmp/ca"
post -d '' $base/mail/1 >/dev/null
wait_for "$tmp/log" "said too much before the line was safe"
is "nor does speaking too early" "$(grep -c 'signed in' "$tmp/mail/log" || true)" 0
stop

server tls "$tmp/cert" "$tmp/key"
app SMTP_URL=smtps://ada:pw@localhost:$smtp "$FROM"
post -d '' $base/mail/1 >/dev/null
wait_for "$tmp/log" "no safe line to localhost" 100
is "a certificate nobody vouches for gets no letter" "$(grep -c 'signed in' "$tmp/mail/log" || true)" 0
stop

server silent
app SMTP_URL=smtp://localhost:$smtp "$FROM"
post -d '' $base/mail/1 >/dev/null
wait_for "$tmp/mail/log" call
t=$(curl -s -o /dev/null -w '%{time_total}' $base/)
is "pages are fast while a mail server hangs" "$(echo "$t" | awk '{print ($1 < 0.1)}')" 1
note "Second" "saved while mail hangs" >/dev/null
is "so is saving" "$(curl -s -o /dev/null -w '%{time_total}\n' -H "Cookie: __Host-session=$who" $base/notes.csv | awk '{print ($1 < 0.1)}')" 1
stop

is "a setting that cannot work stops the app" "$(cd "$tmp"; PORT=$port SMTP_URL=smtps://ada:secret%zz@x.y MAIL_FROM=a@b.c "$STARTER_BIN" 2>&1 | grep -c 'a % that means nothing')" 1
is "without showing the password" "$(cd "$tmp"; PORT=$port SMTP_URL=smtps://ada:secret%zz@x.y MAIL_FROM=a@b.c "$STARTER_BIN" 2>&1 | grep -c secret)" 0
is "sending without the site's address stops the app" "$(cd "$tmp"; SITE_URL='' PORT=$port SMTP_URL=smtps://x.y MAIL_FROM=a@b.c "$STARTER_BIN" 2>&1 | grep -c 'set SITE_URL too')" 1
exit $bad
