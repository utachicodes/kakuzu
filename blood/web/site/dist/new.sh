#!/bin/sh
# Makes a Kakuzu app: curl -fsSL https://kakuzu.utachi.website/new.sh | sh -s my-app
# It writes one new folder and nothing else.
# KAKUZU_REPO and KAKUZU_REF pick another copy of Kakuzu, for working on Kakuzu itself.
set -eu

stop() { echo "kakuzu: $1" >&2; exit 1; }

main() {
  name=${1:-}
  repo=${KAKUZU_REPO:-https://github.com/utachicodes/kakuzu.git}
  [ -n "$name" ] || stop "give your app a name: sh -s my-app"
  case $name in [!a-z]* | *[!a-z0-9-]* | *- | *--*) stop "use lower-case letters, digits and single hyphens, starting with a letter" ;; esac
  case $name in kakuzu | std | html | http | bsqlite | md | schedule | tls) stop "'$name' is taken by a package Kakuzu uses" ;; esac
  [ ! -e "$name" ] || stop "$name already exists here"
  command -v git >/dev/null || stop "git is missing"
  PATH="$HOME/.blood/bin:$PATH"
  command -v blood >/dev/null || stop "Blood is missing. Install it, then run this again:
  curl -fsSL https://blood-lang.org/install.sh | sh -s -- --version 0.0.25"
  case $(blood --version) in "blood 0.0.25 "*) ;; *) echo "kakuzu: made for Blood 0.0.25, you have $(blood --version | cut -d' ' -f2). It may not build." >&2 ;; esac

  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT
  git init -q "$tmp/repo"
  git -C "$tmp/repo" fetch -q --depth 1 "$repo" "${KAKUZU_REF:-main}" || stop "cannot download Kakuzu"
  rev=$(git -C "$tmp/repo" rev-parse FETCH_HEAD)
  git -C "$tmp/repo" archive FETCH_HEAD blood/web/starter | tar -x -C "$tmp"
  app="$tmp/blood/web/starter"

  # A name like my-app becomes my_app in code.
  space=$(printf %s "$name" | tr - _)
  for f in "$app"/src/*.blood; do sed "s/^namespace starter\$/namespace $space/" "$f" > "$tmp/f"; cat "$tmp/f" > "$f"; done
  sed "s/starter/$name/g" "$app/README.md" > "$tmp/f"; cat "$tmp/f" > "$app/README.md"
  cat > "$app/package.blood" <<END
Package {
    name: "$space"
    version: "0.0.1"
    entry: "$space.main"
    src: "src"
    toolchain: "0.0.25"
    deps: [
        Dep {
            name: "kakuzu"
            source: .Git { url: "$repo", rev: "$rev", path: "blood/web/kakuzu" }
            caps: [.Clock, .Env, .Fs, .Net, .Process, .Random, .Scheduler, .Stdio]
        }
    ]
    // What the packages under Kakuzu may touch. Blood refuses anything not listed.
    grants: [
        Grant { via: ["kakuzu", "bsqlite"], caps: [.Clock, .Fs, .Random, .Stdio] }
        Grant { via: ["kakuzu", "http"], caps: [.Clock, .Fs, .Net, .Process, .Random, .Scheduler] }
        Grant { via: ["kakuzu", "http", "schedule"], caps: [.Clock] }
        Grant { via: ["kakuzu", "time"], caps: [.Fs] }
        Grant { via: ["kakuzu", "tls"], caps: [.Fs] }
        Grant { via: ["kakuzu", "tls.io"], caps: [.Fs, .Net] }
    ]
}
END
  (cd "$app" && blood pkg lock) > "$tmp/log" 2>&1 || { cat "$tmp/log" >&2; stop "cannot fetch the packages"; }
  mv "$app" "$name"
  echo "Made $name. Next:"
  echo
  echo "  cd $name"
  echo "  blood run     # http://localhost:3000"
}

main "$@"
