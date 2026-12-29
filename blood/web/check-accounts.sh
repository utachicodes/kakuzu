#!/bin/sh
# Runs the starter app and uses its accounts and notes over HTTP: once as a visitor, once as an attacker.
set -eu
cd "$(dirname "$0")"
tmp=$(mktemp -d)
pid=
trap '[ -z "$pid" ] || kill "$pid" 2>/dev/null || true; rm -rf "$tmp"' EXIT
[ -n "${STARTER_BIN:-}" ] || { blood build starter.main -o "$tmp/starter" --release; STARTER_BIN="$tmp/starter"; }
port=${CHECK_PORT:-8798}
base=http://localhost:$port
start() {
  (ln -sfn "$PWD/starter/public" "$tmp/public"; cd "$tmp" && PORT=$port exec "$STARTER_BIN" 2>"$tmp/log") & pid=$!
  # The first start of a new program can take seconds while macOS scans it.
  for _ in $(seq 50); do curl -sf -o /dev/null $base/ && return; sleep 0.2; done
  echo "FAIL the app did not start in 10 seconds"; cat "$tmp/log"; exit 1
}
bad=0
is() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: wanted '$3', got '$2'"; bad=1; fi; }
# A live page never ends, so curl giving up on one (28) is fine. Anything else is not.
ended() { [ "$1" = 28 ] || { echo "FAIL curl stopped with $1" >&2; return 1; }; }
# post PATH TOKEN DATA... -> "status location"; the new cookie lands in $tmp/cookie
post() {
  path=$1 token=$2; shift 2
  curl -sN --max-time "${WAIT:-10}" -o "$tmp/body" -D "$tmp/head" -H "Cookie: __Host-session=$token" -H "Sec-Fetch-Site: ${SITE:-same-origin}" "$@" "$base$path" || ended $?
  tr -d '\r' < "$tmp/head" > "$tmp/h"
  sed -n 's/^[Ss]et-[Cc]ookie: __Host-session=\([^;]*\).*/\1/p' "$tmp/h" > "$tmp/cookie"
  echo "$(sed -n '1s/[^ ]* \([0-9]*\).*/\1/p' "$tmp/h") $(sed -n 's/^[Ll]ocation: //p' "$tmp/h")"
}
get() { curl -sN --max-time "${WAIT:-10}" -o "$tmp/body" -w '%{http_code}' -H "Cookie: __Host-session=$2" "$base$1" || ended $?; }
form() { echo "--data-urlencode email=$1 --data-urlencode password=$2"; }

start
is "private page sends strangers to sign in" "$(post /account '' -X GET)" "303 /login"
is "short password refused" "$(post /signup '' $(form ada@example.com short))" "303 /signup?problem=short"
is "sign up" "$(post /signup '' $(form ada@example.com correct-horse-battery))" "303 /account"
one=$(cat "$tmp/cookie")
is "cookie flags" "$(sed -n 's/^[Ss]et-[Cc]ookie: __Host-session=[^;]*; //p' "$tmp/h")" "Path=/; Max-Age=2592000; Secure; HttpOnly; SameSite=Lax"
is "private page opens" "$(get /account "$one")" 200
is "page names the user" "$(grep -c "ada@example.com" "$tmp/body")" 1
is "private page is not cached" "$(curl -s -D - -o /dev/null -H "Cookie: __Host-session=$one" $base/account | tr -d '\r' | grep -ic '^cache-control: no-store')" 1
# Finished pages are kept for a second. Two people ask for the same address over and over at the same time.
many() { i=0; set --; while [ $i -lt 400 ]; do set -- "$@" "$base/"; i=$((i+1)); done; curl -s ${who:+-H "Cookie: __Host-session=$who"} "$@"; }
(who=$one many > "$tmp/mine") & hers=$!
who= many > "$tmp/theirs"; wait $hers
is "400 pages for a stranger, none of them hers" "$(grep -c '</html>' "$tmp/theirs") $(grep -c 'action="/signout"' "$tmp/theirs" || true)" "400 0"
is "400 pages for her, none of them a stranger's" "$(grep -c '</html>' "$tmp/mine") $(grep -c 'action="/signout"' "$tmp/mine" || true)" "400 400"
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
is "notes need a user" "$(get /notes '')" 303
is "nobody can post one signed out" "$(post /notes '' -d title=x)" "303 /login"
is "save a note" "$(post /notes "$three" --data-urlencode "title='); drop table notes; --" --data-urlencode "body=<script>alert(1)</script>")" "303 /notes"
is "it leaves a notice for the next page" "$(grep -ic '^set-cookie: __Host-notice=Note%20saved\.; Path=/; Max-Age=60; Secure; HttpOnly' "$tmp/h")" 1
is "which says it" "$(WAIT=1 post /notes "$three; __Host-notice=Note%20saved." -X GET; grep -c 'role="status">Note saved.<' "$tmp/body")" "200 
1"
is "and forgets it" "$(grep -ic '^set-cookie: __Host-notice=; Path=/; Max-Age=0' "$tmp/h")" 1
is "a forged notice is only text" "$(WAIT=1 post /notes "$three; __Host-notice=%3Cscript%3Ex%3C/script%3E" -X GET > /dev/null; grep -c '<script' "$tmp/body" || true)" 0
is "notes page opens" "$(WAIT=1 get /notes "$three")" 200
is "with the note in it" "$(grep -c 'class="kakuzu-now"' "$tmp/body")" 1
is "SQL in a note is only text" "$(grep -c "drop table notes; --</h2>" "$tmp/body")" 1
is "a script in a note is only text" "$(grep -c '<script' "$tmp/body" || true)" 0
is "same title again" "$(WAIT=1 post /notes "$three" --data-urlencode "title='); drop table notes; --" --data-urlencode "body=keep me")" "422 "
is "it says why and keeps the text" "$(grep -cE 'already have a note|keep me' "$tmp/body")" 2
is "no title" "$(WAIT=1 post /notes "$three" -d 'title=+&body=kept')" "422 "
is "that keeps the text too" "$(grep -c '^kept</textarea>' "$tmp/body")" 1
is "a title over the limit" "$(WAIT=1 post /notes "$three" -d "title=$(printf '%081d' 0)")" "422 "
is "note from another site" "$(SITE=cross-site post /notes "$three" -d title=x)" "403 "
is "a link cannot delete" "$(get /notes/1/delete "$three")" 405
is "a refused note leaves no notice" "$(WAIT=1 post /notes "$three" -d 'title=+' > /dev/null; grep -ic 'notice=Note' "$tmp/h" || true)" 0
post /signup '' $(form eve@example.com correct-horse-battery) > /dev/null; eve=$(cat "$tmp/cookie")
get /notes/list "$eve" > /dev/null
is "someone else sees no notes" "$(grep -c 'No notes yet' "$tmp/body")" 1
post /notes/1/delete "$eve" -d '' > /dev/null
post /notes/1%20or%201=1/delete "$eve" -d '' > /dev/null
get /notes/list "$three" > /dev/null
is "and cannot delete them" "$(grep -c "drop table notes; --</h2>" "$tmp/body")" 1
is "the spreadsheet needs a user" "$(get /notes.csv '')" 303
post /notes "$eve" --data-urlencode 'title==1+1' --data-urlencode 'body=**bold** [x](javascript:x())' > /dev/null
is "the spreadsheet downloads" "$(post /notes.csv "$eve" -X GET; grep -i '^content-disposition' "$tmp/h")" "200 
Content-Disposition: attachment; filename=\"notes.csv\""
is "with their notes, and no formula" "$(cut -d, -f1 "$tmp/body" | tr -d '\r')" "title
'=1+1"
is "Markdown is shown" "$(get /notes/list "$eve" > /dev/null; grep -c '<strong>bold</strong>' "$tmp/body")" 1
is "without its bad link" "$(grep -c 'href="javascript' "$tmp/body" || true)" 0
for n in $(seq 21); do echo "title=n$n" ; done | xargs -P 4 -I{} curl -s -o /dev/null -H "Cookie: __Host-session=$eve" -H 'Sec-Fetch-Site: same-origin' -d {} $base/notes
# send TOKEN FILE [curl options]: a note with a photo
send() { token=$1 file=$2; shift 2; WAIT=5 post /notes "$token" -F "title=photo $(basename "$file")" -F "photo=@$file" "$@"; }
{ printf 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAAAAAA6fptV' | base64 -d; printf '\000\000\000\003tEXtGPSxxxx'; printf 'AAAACklEQVR4nGNgAAAAAgABSK+kcQAAAABJRU5ErkJggg==' | base64 -d; } > "$tmp/dot.png"
echo '<svg xmlns="http://www.w3.org/2000/svg" onload="alert(1)"/>' > "$tmp/fake.png"
head -c 6000000 /dev/zero > "$tmp/six"; head -c 21000000 /dev/zero > "$tmp/huge"
is "a photo can be sent" "$(send "$three" "$tmp/dot.png")" "303 /notes"
get /notes/list "$three" > /dev/null
shot=$(grep -o '/notes/[0-9]*/photo' "$tmp/body" | head -1)
is "it opens" "$(get "$shot" "$three")" 200
is "without its hidden notes" "$(grep -ac GPS "$tmp/body" || true) $(wc -c < "$tmp/body" | tr -d ' ')" "0 $(($(wc -c < "$tmp/dot.png") - 15))"
is "as a picture nobody caches" "$(post "$shot" "$three" -X GET > /dev/null; grep -icE '^(content-type: image/png|cache-control: no-store|x-content-type-options: nosniff)' "$tmp/h")" 3
is "someone else cannot open it" "$(get "$shot" "$eve")" 404
is "nor can a stranger" "$(get "$shot" '')" 303
is "a page dressed as a picture is refused" "$(WAIT=1 send "$three" "$tmp/fake.png")" "422 "
is "6 MB is over the field's limit, and says so" "$(WAIT=2 send "$three" "$tmp/six" > /dev/null; grep -c 'at most 5 MB. This is 6 MB' "$tmp/body")" 1
is "21 MB is over the form's" "$(send "$three" "$tmp/huge")" "413 "
is "a large file from a stranger" "$(send '' "$tmp/six")" "303 /login"
is "a large file from another site" "$(SITE=cross-site send "$three" "$tmp/six")" "403 "
is "a large body where no files go" "$(post /login '' --data-binary "@$tmp/six")" "413 "
is "a file where no files go" "$(post /login '' -F "x=@$tmp/dot.png")" "415 "
is "a damaged form" "$(post /notes "$three" -H 'Content-Type: multipart/form-data; boundary=x' -d '--x')" "400 "
is "a large body with no size given" "$(post /notes "$three" -H 'Transfer-Encoding: chunked' -H 'Expect:' -F "title=x" -F "photo=@$tmp/six")" "413 "
post "$(echo "$shot" | sed 's/photo/delete/')" "$three" -d '' > /dev/null
is "deleting the note deletes the photo" "$(get "$shot" "$three")" 404
# Pictures that need work, made here: one row of colors, repeated.
python3 -I - "$tmp" <<'PY'
import os, struct, sys, zlib
def png(name, w, h):
    row = os.urandom(w * 3)
    block = lambda kind, b: struct.pack(">I", len(b)) + kind + b + struct.pack(">I", zlib.crc32(kind + b))
    data = zlib.compress(b"\0" + row + (b"\2" + bytes(w * 3)) * (h - 1), 1)
    open(f"{sys.argv[1]}/{name}.png", "wb").write(b"\x89PNG\r\n\x1a\n" + block(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + block(b"IDAT", data) + block(b"IEND", b""))
png("wide", 2000, 1000); png("large", 5000, 5000); png("vast", 6000, 6000)
PY
sides() { od -An -tu1 -j16 -N8 "$tmp/body" | awk 'NR == 1 {print $3*256+$4 "x" $7*256+$8}'; }
post /signup '' $(form pix@example.com correct-horse-battery) > /dev/null; pix=$(cat "$tmp/cookie")
is "a wide photo is sent" "$(send "$pix" "$tmp/wide.png")" "303 /notes"
get /notes/list "$pix" > /dev/null
wide=$(grep -o '/notes/[0-9]*/photo' "$tmp/body" | head -1)
is "it was made to fit" "$(get "$wide" "$pix" > /dev/null; sides)" 1600x800
is "with a small copy" "$(get "$(echo "$wide" | sed 's/photo/small/')" "$pix" > /dev/null; sides)" 480x240
is "36 million pixels are too many" "$(WAIT=3 send "$pix" "$tmp/vast.png" > /dev/null; grep -c 'too many pixels' "$tmp/body")" 1
mkdir "$tmp/up"
crowd=
for n in 1 2 3 4 5 6; do (curl -s -o /dev/null -w '%{redirect_url}' -H "Cookie: __Host-session=$pix" -H 'Sec-Fetch-Site: same-origin' -F "title=large $n" -F "photo=@$tmp/large.png" $base/notes > "$tmp/$n"; mv "$tmp/$n" "$tmp/up/$n") & crowd="$crowd $!"; done
sleep 0.2
curl -s -o /dev/null "$base/?n=[1-20]"
is "20 pages do not wait for 6 large photos" "$([ "$(ls "$tmp/up" | wc -l)" -lt 6 ] && echo early)" early
wait $crowd
is "and all of them were saved" "$(cat "$tmp"/up/* | grep -o 'localhost:[0-9]*/notes' | wc -l | tr -d ' ')" 6
is "22 notes make two pages" "$(get /notes/list "$eve" > /dev/null; grep -c 'Page 1 of 2' "$tmp/body")" 1
is "the second has the last two" "$(get '/notes/list?page=2' "$eve" > /dev/null; grep -o '<h2>' "$tmp/body" | wc -l | tr -d ' ')" 2
is "a silly page number is page 1" "$(get '/notes/list?page=-9%27' "$eve" > /dev/null; grep -c 'Page 1 of 2' "$tmp/body")" 1
curl -sN --max-time 4 -H "Cookie: __Host-session=$three" $base/notes > "$tmp/mine" & mine=$!
curl -sN --max-time 4 -H "Cookie: __Host-session=$eve" $base/notes > "$tmp/hers" & hers=$!
sleep 0.5
post /notes "$three" -d 'title=breaking+news' > /dev/null
sleep 0.5
is "an open page gets the new note" "$(grep -c 'breaking news</h2>' "$tmp/mine")" 1
is "nobody else's open page does" "$(grep -c 'breaking news' "$tmp/hers" || true)" 0
get /notes/list "$three" > /dev/null
post "$(grep -o '/notes/[0-9]*/delete' "$tmp/body" | head -1)" "$three" -d '' > /dev/null
post /signout "$eve" -d '' > /dev/null
sleep 0.5
is "signing out ends an open page" "$(grep -c 'no longer available' "$tmp/hers")" 1
wait $mine $hers || true
: > "$tmp/codes"
for _ in 1 2 3 4; do for _ in $(seq 20); do echo x; done | xargs -P 4 -I{} curl -sN --max-time 5 -o /dev/null -w '%{http_code}\n' -H "Cookie: __Host-session=$three" -H 'Sec-Fetch-Site: cross-site' -d title= $base/notes >> "$tmp/codes"; done
is "another site cannot use up someone's tries" "$(sort -u "$tmp/codes")" 403
seq 80 | xargs -P 8 -I{} curl -sN --max-time 1 -o /dev/null -w '%{http_code}\n' -H "Cookie: __Host-session=$three" -H 'Sec-Fetch-Site: same-origin' -d title= $base/notes > "$tmp/codes" || true
is "too many tries are stopped" "$(sort -u "$tmp/codes" | tr '\n' ' ')" "422 429 "
is "and told how long to wait" "$(for _ in 1 2 3 4 5 6; do WAIT=0.2 post /notes "$three" -d title= > /dev/null; ! grep -q " 429" "$tmp/h" || break; done; grep -cE '^[Rr]etry-[Aa]fter: [1-9]' "$tmp/h")" 1
is "reading still works" "$(get /notes/list "$three")" 200
# Confirming an address. Letters are printed in the log, so the links are there.
link() { sleep 0.6; sed -n "s|^  http://localhost:$port/$1?link=||p" "$tmp/log" | tail -1; }
letters() { sleep 0.6; grep -c '^  Subject: Reset' "$tmp/log" || true; }
is "sign up sends a link" "$(post /signup '' $(form gil@example.com correct-horse-battery))" "303 /account"
gil=$(cat "$tmp/cookie"); mine=$(link confirm)
post /signup '' $(form mal@example.com correct-horse-battery) > /dev/null; mal=$(cat "$tmp/cookie")
is "mail waits for a confirmed address" "$(post /mail/1 "$gil" -d '')" "303 /confirm"
is "opening the link shows a button" "$(get "/confirm?link=$mine" "$gil")" 200
is "and confirms nothing" "$(post /mail/1 "$gil" -d '')" "303 /confirm"
is "signed out, the link asks who you are" "$(post "/confirm?link=$mine" '' -d '')" "303 /login"
is "nobody confirms an address for someone else" "$(post "/confirm?link=$mine" "$mal" -d '')" "303 /confirm?link=$mine&problem=account"
is "a made-up link confirms nothing" "$(post "/confirm?link=AAAA" "$gil" -d '')" "303 /confirm?link=AAAA&problem=link"
is "a dead link offers a new one" "$(get "/confirm?link=AAAA&problem=link" "$gil" > /dev/null; grep -c 'Send the link' "$tmp/body")" 1
is "its owner can" "$(post "/confirm?link=$mine" "$gil" -d '')" "303 /account"
is "now mail is open to them" "$(post /mail/999999 "$gil" -d '')" "404 "
is "the link works once here too" "$(post "/confirm?link=$mine" "$gil" -d '')" "303 /confirm?link=$mine&problem=link"
is "a new address needs the password" "$(post /account/email "$gil" $(form gil@new.example wrong-horse-battery))" "303 /account/email?problem=wrong"
is "a new address" "$(post /account/email "$gil" $(form gil@new.example correct-horse-battery))" "303 /account"
moved=$(link confirm)
is "is not theirs until they open the link" "$(get /account "$gil" > /dev/null; grep -c 'gil@example.com' "$tmp/body")" 1
is "then it is" "$(post "/confirm?link=$moved" "$gil" -d '' > /dev/null; get /account "$gil" > /dev/null; grep -c 'gil@new.example' "$tmp/body")" 1
sleep 0.6
is "the old address is told" "$(grep -A1 'To: gil@example.com' "$tmp/log" | grep -c 'address was changed')" 1

# Forgotten passwords.
post /signup '' $(form flo@example.com correct-horse-battery) > /dev/null; flo=$(cat "$tmp/cookie")
is "asking for a new password" "$(post /forgot '' -H 'Host: evil.example' --data-urlencode email=flo@example.com)" "303 /login"
first=$(link reset)
is "the letter ignores a made-up host" "$(grep -c evil "$tmp/log" || true) ${#first}" "0 43"
said=$(grep -i '^set-cookie' "$tmp/h")
is "a stranger's address gets the same answer" "$(post /forgot '' --data-urlencode email=nobody@example.com) $([ "$(grep -i '^set-cookie' "$tmp/h")" = "$said" ] && echo same)" "303 /login same"
is "and no letter" "$(letters)" 1
is "opening the link shows a form" "$(get "/reset?link=$first" '')" 200
is "and changes nothing" "$(get /account "$flo")" 200
is "a short password keeps the link" "$(post "/reset?link=$first" '' -d next=short)" "303 /reset?link=$first&problem=short"
is "a made-up link" "$(post /reset?link=AAAA '' -d next=brand-new-battery)" "303 /reset?link=AAAA&problem=link"
is "no link at all" "$(post /reset '' -d next=brand-new-battery)" "303 /reset?problem=link"
is "a link from another site" "$(SITE=cross-site post "/reset?link=$first" '' -d next=brand-new-battery)" "403 "
is "the link sets a new password" "$(post "/reset?link=$first" '' -d next=brand-new-battery)" "303 /login"
is "nobody is signed in by it" "$(grep -c '__Host-session=[^;]' "$tmp/h" || true)" 0
is "every device is signed out" "$(get /account "$flo")" 303
is "the link works once" "$(post "/reset?link=$first" '' -d next=another-new-battery)" "303 /reset?link=$first&problem=link"
is "the old password is gone" "$(post /login '' $(form flo@example.com correct-horse-battery))" "303 /login?problem=wrong"
is "the new one works" "$(post /login '' $(form flo@example.com brand-new-battery))" "303 /account"
for _ in 1 2 3 4 5; do post /forgot '' --data-urlencode email=flo@example.com > /dev/null; done
is "three letters an hour, no more" "$(letters)" 3
second=$(link reset)
kill "$pid"; wait "$pid" 2>/dev/null || true
start
python3 -I -c "import sqlite3,sys; d=sqlite3.connect(sys.argv[1]); d.execute('update kakuzu_links set expires = unixepoch() - 1'); d.commit()" "$tmp/app.db"
is "an old link" "$(post "/reset?link=$second" '' -d next=another-new-battery)" "303 /reset?link=$second&problem=link"
is "session survives a restart" "$(get /account "$three")" 200
get /notes/list "$three" > /dev/null
is "and so does the note" "$(grep -c "drop table notes; --</h2>" "$tmp/body")" 1
is "delete it" "$(post /notes/1/delete "$three" -d '')" "303 /notes"
get /notes/list "$three" > /dev/null
is "it is gone" "$(grep -c 'No notes yet' "$tmp/body")" 1
is "sign out" "$(post /signout "$three" -d '')" "303 /"
is "signed-out session is dead" "$(get /account "$three")" 303
for _ in 1 2 3 4 5 6 7 8 9 10; do post /login '' $(form ada@example.com wrong-horse-battery) > "$tmp/last"; done
is "guessing is stopped" "$(cat "$tmp/last")" "303 /login?problem=wait"
is "even with the right password" "$(post /login '' $(form ada@example.com brand-new-battery))" "303 /login?problem=wait"
is "database holds no password or session" "$(cat "$tmp"/app.db* | grep -acE "battery|$three" || true)" 0
is "database is private to its owner" "$(ls -l "$tmp"/app.db* | cut -c1-10 | sort -u)" "-rw-------"
is "check runs the queries" "$(cd "$tmp" && "$STARTER_BIN" check 2>&1)" "Every page is fine."
is "export refuses pages with data" "$(cd "$tmp" && "$STARTER_BIN" export out 2>&1 | grep -c 'cannot become a file')" 1
is "nothing logged" "$(grep -vc 'http://localhost' "$tmp/log" || true)" 0
# Safari takes no Secure cookie on http://localhost, so it gets others there, and nowhere else.
mac='User-Agent: Mozilla/5.0 (Macintosh) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.0 Safari/605.1.15'
names() { sed -n 's/^[Ss]et-[Cc]ookie: \([^=]*\)=.*/\1/p' "$tmp/h" | sort -u | tr '\n' ' '; }
post /signup '' $(form kim@example.com correct-horse-battery) -H "$mac" -H "Origin: $base" > /dev/null
is "Safari on this computer can sign up" "$(names)" "local-notice local-session "
kim=$(sed -n 's/^[Ss]et-[Cc]ookie: local-session=\([^;]*\).*/\1/p' "$tmp/h")
is "and is known by it" "$(curl -s -o /dev/null -w '%{http_code}' -H "$mac" -H "Cookie: local-session=$kim" $base/account)" 200
is "no other browser is" "$(curl -s -o /dev/null -w '%{http_code}' -H "Cookie: local-session=$kim" $base/account)" 303
is "nor Safari behind a proxy" "$(curl -s -o /dev/null -w '%{http_code}' -H "$mac" -H 'X-Forwarded-For: 192.0.2.1' -H "Cookie: local-session=$kim" $base/account) $(curl -s -o /dev/null -w '%{http_code}' -H "$mac" -H 'Host: example.com' -H "Cookie: local-session=$kim" $base/account)" "303 303"
post /login '' $(form kim@example.com correct-horse-battery) -H "$mac" -H 'Origin: https://example.com' > /dev/null
is "a page on a real site never gets one" "$(names)" "__Host-session "
# A second step at sign-in. code KEY OFFSET -> the six digits, that many turns from now.
code() { python3 -I -c "import base64,hashlib,hmac,struct,sys,time; k=base64.b32decode(sys.argv[1]); m=hmac.new(k,struct.pack('>Q',int(time.time())//30+int(sys.argv[2])),hashlib.sha1).digest(); o=m[19]&15; print('%06d'%((struct.unpack('>I',m[o:o+4])[0]&0x7fffffff)%1000000))" "$1" "$2"; }
post /signup '' $(form ida@example.com correct-horse-battery) > /dev/null; ida=$(cat "$tmp/cookie")
is "a second step needs the password" "$(post /account/second-step "$ida" -d password=wrong-horse-battery)" "303 /account/second-step?problem=wrong"
is "a key for the phone" "$(post /account/second-step "$ida" -d password=correct-horse-battery)" "303 /account/second-step"
get /account/second-step "$ida" > /dev/null
key=$(sed -n 's/.*into it: <code>\([A-Z2-7 ]*\)<.*/\1/p' "$tmp/body" | tr -d ' '); spare=$(grep -o '<code>[a-z2-7]\{5\}-[a-z2-7]\{5\}' "$tmp/body" | sed -n '3s/<code>//p')
is "with a picture to scan" "${#key} $(grep -c '<svg class="qr"' "$tmp/body")" "32 1"
is "a wrong code turns nothing on" "$(post /account/second-step/confirm "$ida" -d code=x)" "303 /account/second-step/confirm?problem=code"
is "and shows the key again" "$(get "/account/second-step/confirm?problem=code" "$ida") $(grep -c 'role="alert"' "$tmp/body") $(grep -c '<svg class="qr"' "$tmp/body")" "200 1 1"
is "a right one does" "$(post /account/second-step/confirm "$ida" -d code=$(code $key 0))" "303 /account/second-step"
is "the key is not shown again" "$(get /account/second-step "$ida" > /dev/null; grep -cE "qr|$spare" "$tmp/body" || true)" 0
is "the password is no longer enough" "$(post /login '' $(form ida@example.com correct-horse-battery))" "303 /code"
half=$(cat "$tmp/cookie")
is "and opens nothing" "$(get /account "$half") $(get /notes "$half") $(post /account/second-step/stop "$half" -d password=correct-horse-battery)" "303 303 303 /login"
is "a used code is refused" "$(post /code "$half" -d code=$(code $key -1))" "303 /code?problem=code"
is "a code from another site is refused" "$(SITE=cross-site post /code "$half" -d code=$(code $key 1))" "403 "
is "the next code signs in" "$(post /code "$half" -d code=$(code $key 1))" "303 /account"
is "with a new session" "$([ "$(cat "$tmp/cookie")" != "$half" ] && get /account "$(cat "$tmp/cookie")") $(get /account "$half")" "200 303"
post /login '' $(form ida@example.com correct-horse-battery) > /dev/null; half=$(cat "$tmp/cookie")
is "a recovery code signs in" "$(post /code "$half" -d code=$spare)" "303 /account"
post /login '' $(form ida@example.com correct-horse-battery) > /dev/null; half=$(cat "$tmp/cookie")
is "once" "$(post /code "$half" -d code=$spare)" "303 /code?problem=code"
is "without the password there is no code to give" "$(post /code '' -d code=$(code $key 1))" "303 /login"
for _ in $(seq 40); do echo x; done | xargs -P 8 -I{} curl -s -o /dev/null -w '%{redirect_url}\n' -H "Cookie: __Host-session=$half" -H 'Sec-Fetch-Site: same-origin' -d code=000000 $base/code | sed 's/.*=//' | sort | uniq -c | tr -s ' ' > "$tmp/codes"
is "forty guesses at once give ten" "$(tr -d '\n' < "$tmp/codes")" " 7 code 33 wait"
is "and one letter to the owner" "$(sleep 0.6; grep -c 'Subject: Someone knows' "$tmp/log")" 1
# Sign-ins at the same moment. Pages may not wait for them, and guesses may not slip through together.
for n in $(seq 8); do post /signup '' $(form "crowd$n@example.com" correct-horse-battery) > /dev/null; done
mkdir "$tmp/in"
crowd=
for n in $(seq 8); do
  (for m in 1 2 3 4 5 6 7 8; do curl -s -o /dev/null -w '%{redirect_url}' -H 'Sec-Fetch-Site: same-origin' $(form "crowd$n@example.com" correct-horse-battery) $base/login > "$tmp/in/$n-$m"; done) & crowd="$crowd $!"
done
while [ "$(ls "$tmp/in" | wc -l)" -lt 8 ]; do sleep 0.01; done
curl -s -o /dev/null "$base/?n=[1-20]"
is "20 pages do not wait for 64 sign-ins" "$([ "$(ls "$tmp/in" | wc -l)" -lt 56 ] && echo early)" early
wait $crowd
is "and all of them worked" "$(cat "$tmp"/in/* | grep -o 'localhost:[0-9]*/account' | wc -l | tr -d ' ')" 64
crowd=
for n in $(seq 30); do curl -s -o /dev/null -w '%{redirect_url}\n' -H 'Sec-Fetch-Site: same-origin' $(form crowd1@example.com wrong-horse-battery) $base/login > "$tmp/in/guess$n" & crowd="$crowd $!"; done
wait $crowd
is "30 guesses at once are 10 guesses" "$(cat "$tmp"/in/guess* | grep -c 'problem=wrong')" 9
# Pulled out of the wall: what was saved is still there.
post /signup '' $(form last@example.com correct-horse-battery) > /dev/null; kill -9 "$pid"; wait "$pid" 2>/dev/null || true
start
is "a sudden stop loses nothing" "$(post /login '' $(form last@example.com correct-horse-battery))" "303 /account"
exit $bad
