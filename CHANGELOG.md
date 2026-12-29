# Changelog

Format: newest first. Pre-1.0 policy lives in `docs/release.md`.

## Unreleased

### Website and Blood framework

- Kakuzu now needs Blood 0.0.26. Change your `package.blood`: set `toolchain` to
  `"0.0.26"` and Kakuzu's `rev` to a commit from after this change, then run
  `blood pkg lock`.
- Pages are faster. The same page asked for again in the same second is made once,
  unless someone is signed in or it reads the database. The website's home page
  went from about 8,400 to about 80,000 requests a second. Pages that must be
  built each time are copied less.
- New website at `blood/web/site`, written with Kakuzu on Blood. It ships no
  JavaScript and its content policy refuses scripts.
- `blood/web/kakuzu`: routes with parameters, `kakuzu.view` templates with
  contextual escaping, security headers on every response, same-site
  redirects, and one program that serves, lists routes or exports the site.
- `check` lists dead links, unlabelled fields, images without alt text, scripts
  and other faults on every page. `export` stops when it finds any.
- An unknown command is an error. It used to start the server.
- One command makes a new app with sign in, a private page and tests:
  `curl -fsSL https://kakuzu.utachi.website/new.sh | sh -s my-app`.
- Accounts for Kakuzu on Blood: sign up, sign in, private pages, change
  password and sign out, with Argon2id, hashed session tokens and a limit on
  guessing. `blood/web/starter` is a whole app that uses them.
- Your own data in SQLite: `kakuzu.sql` keeps values out of the statement,
  `read` and `write` run it, and `app.step` changes the tables once each.
- Forms from one list of fields: the HTML, the browser's checks, the server's
  checks and the messages. A refused form keeps what was typed.
- `check` also runs every query behind every page against empty tables.
- Menus, dialogs, tabs and accordions with no JavaScript: `kakuzu.menu`, `dialog`,
  `tabs` and `accordion`. They work by keyboard in Chromium, Firefox and WebKit.
  The starter has an account menu and asks before deleting every note.
- Pages that update while they are open, with no JavaScript: `kakuzu.live` shows
  a `kakuzu.part` and sends it again when data changes. The starter's notes use it.
- Pages no longer wait while someone signs in: passwords are hashed on other
  threads. With 20 people signing in at once on one Linux core, a page went
  from 535 ms to 0.5 ms.
- `app.fit_pictures("/notes", 1600, 480)` makes photos smaller when they are sent
  and adds a small copy for lists. No page waits for it.
- French, and any time zone: `app.language(.French)` and `app.time_zone("Africa/Dakar")`.
  Dates, counts, form messages, sign-in problems, live pages and letters follow. Use
  `r.when(at)`, `r.date(at)` and `r.count(n, "note")` in place of `kakuzu.when` and its family.
- **Change your `package.blood`:** add `Grant { via: ["kakuzu", "time"], caps: [.Fs] }` to
  the grants. That package reads the time zones.
- A second step at sign-in: codes from any authenticator app, ten recovery codes, and a letter
  to the owner when someone guesses. The starter has the pages. `kakuzu.qr` draws the QR code
  and works for any other text.
- Sign in with GitHub or Google: `app.sign_in_with(.GitHub, "/account")`, a link, and two keys
  in the environment. Accounts are joined only when both sides checked the address.
- Signing in works in Safari on `http://localhost`. Set `SITE_URL` on a real server, which turns that off.
- Live pages are tested in Chrome, Firefox and WebKit on every change.
- A saved change waits for the disk once instead of about four times. New data
  now goes to `app.db-wal` first, so copy a running app's database with
  `sqlite3 app.db ".backup copy.db"`, not by copying `app.db` alone.
- A standard library: safe Markdown, dates and "5 minutes ago", slugs, counts,
  paging, one-time notices, spreadsheet downloads and JSON. The website shows
  each one at `/library`, and the starter uses most of them.
- File uploads, only on paths you name with `allow_upload`. `.picture()` checks the
  file itself and removes where and when a photo was taken. Too large, from
  another site or from a stranger on a private path: refused before it arrives.
  The starter's notes take a photo.
- Limits on how often someone may call a route, `app.limit(.Post, "/contact", 5, 60)`,
  by account or by the address your proxy reports. Large files on their way share a
  fixed amount of memory.
- A slow phone gets more than a minute to send a file. A silent sender is dropped
  after 20 seconds.
- Mail: `.mail(to, subject, text)` on an answer saves a letter with the change, and
  another thread sends it over SMTP and tries again when it cannot. Set `SMTP_URL`
  and `MAIL_FROM`. Without them letters are printed.
- **Change your `main`:** an app with a database now says `provide { kakuzu.Host }`
  instead of `provide { std.sys.Host }`, because it uses a second thread.
- A forgotten password can be reset by email: `kakuzu.send_reset` and
  `kakuzu.reset_password`. The starter has both pages. Set `SITE_URL` along with `SMTP_URL`.
- Kakuzu can check that an email address belongs to the person: a link after sign-up,
  `app.require_confirmed`, and `kakuzu.change_email`. The starter has the pages.
- Date and password fields. The starter's sign-in pages use them.
- The server runs on `epoll` or `kqueue`, no longer on `io_uring`.
- The website has a sitemap, canonical addresses and a clearer title for search engines.
- `run_with_accounts` is now `run_with_database`.
- `export` refuses private pages and pages that read the database. It used to
  write empty files for private ones.
- The starter has private notes.
- A restart on Linux no longer fails with "address already in use". The kernel
  can hold the port briefly after the old process exits, so Kakuzu waits for it.
- Errors that stop the server say what failed.
- A form sent from another site is refused on every POST. `Referrer-Policy`
  is now `same-origin`, so older browsers send the header this needs.
- `bench/frameworks/serve.mjs` compares eight production servers. The home
  page shows the result.
- New icon, two glowing green eyes, used by the site, the README and the
  Rust docs. The pair in the site footer
  blinks and follows the cursor, in CSS alone.
- `bench/frameworks` measures the JavaScript nine frameworks ship for one
  heading and one paragraph.
- `vercel.json` serves the exported site. The previous deployment had no
  static output, so every page was a 404.
- Added `SECURITY.md` and `CODE_OF_CONDUCT.md`. The license names
  Abdoullah Ndao.

### Accessibility

- `Counter` island (#79): the value is a `role="status"` live region, so a
  screen reader announces each change, and the wrapper is a `role="group"`
  named by `label` (default "Counter"). The no-JavaScript render is otherwise
  unchanged.
- `Dialog` gains an optional `label` prop that sets `aria-label`; without it
  the markup is unchanged. The components gallery dialog now sets it.

### Security

- WebSocket upgrades (#78): inbound message/frame size is now capped at
  `App::body_limit` (was the tungstenite default of 64 MiB/16 MiB); the
  handshake requires `Upgrade: websocket`, `Connection: Upgrade` and
  `Sec-WebSocket-Version: 13` (400 / 426 otherwise); new opt-in
  `Context::web_socket_with(WebSocketOptions::new().allowed_origins([..]), ..)`
  returns 403 for a foreign `Origin` (cross-site WebSocket hijacking).
- Server read timeouts and a connection cap (#71). `App::listen`/`serve`
  now disconnect a client that takes more than 30 seconds to send its
  request head (this also bounds an idle keep-alive wait and a socket that
  never sends a byte), answer 408 when a request body is not fully received
  within 30 seconds (a deadline on the whole body, so trickled bytes do not
  extend it), cap open connections at 10,000 (excess clients wait in the OS
  accept queue), and back off exponentially instead of spinning when
  `accept` fails with EMFILE and similar. HTTP/2 connections get keep-alive
  pings. Tunable with `App::header_read_timeout`, `App::read_timeout` and
  `App::max_connections`. Finished connection tasks are now reaped as they
  end instead of accumulating until shutdown.
- CORS: `allow_origin("*")` combined with `allow_credentials(true)` no
  longer reflects every request `Origin` with
  `Access-Control-Allow-Credentials: true` (#68). A wildcard policy now
  always sends a literal `*` and never the credentials header; credentialed
  CORS requires an explicit origin list. `Vary: Origin` is now sent
  whenever the policy is not exactly `*`, including for disallowed or
  absent origins, and is appended instead of replacing an existing `Vary`.
  Behaviour change: apps that relied on the reflect-everything behavior must
  list their origins explicitly.
- Cookies: `Response::cookie` now validates the cookie before emitting
  `Set-Cookie` (#67). A `;`, space, `,`, `"` or control character in the
  value, a non-token name, a `;` in the path, a bad domain, or
  `SameSite=None` without `Secure` fails the response with an internal
  error (500) instead of letting user-controlled text inject attributes.
  New `Cookie::validate()` exposes the same check; `to_header_value()` is
  unchanged and does not validate.
- `static_files` no longer serves hidden paths by default (#69): any
  request whose decoded path has a component starting with `.`
  (`/.env`, `/.git/config`, `/sub/.hidden`, `/%2eenv`), or whose
  symlink target resolves to one, falls through to normal routing.
  New `StaticFiles::dotfiles(true)` opts back in (e.g. `.well-known/`).

### Fixed

- Graceful shutdown (#74): `App::listen`/`serve` no longer hang on ctrl-c
  while a keep-alive, SSE or WebSocket connection is open. Connections now
  get hyper's `graceful_shutdown()` (idle ones close at once), the 5 second
  grace period is a real deadline (`timeout_at`) after which stragglers are
  aborted, and SIGTERM is handled on unix alongside ctrl-c.
- `kakuzu dev` no longer loses edits saved while a rebuild is running (#70):
  the file snapshot is taken before the build, so such an edit triggers
  another rebuild. Symlinked directories under `src/` are no longer followed
  (a link loop overflowed the stack), and `Cargo.lock` and `build.rs` are
  now watched.
- `logger()` now prints the message and `source` chain of 5xx errors to
  stderr, so the detail documented as "for server logs" is actually
  logged (#75).
- `cors()` middleware now adds CORS headers to error responses (handler
  `Err`, 404/405, deferred build errors), so browsers no longer hide the
  real error behind an opaque CORS failure (#73).

### CI

- Auto-tag workflow: when the workspace version on `main` is not tagged yet,
  run fmt/clippy/test/docs checks (stable + MSRV) then push the matching `v*` tag
  for the release workflow.
- Fixed: the release workflow never ran for automatic tags, because
  GitHub starts no workflow for a tag pushed with `GITHUB_TOKEN`.
  Publishing is now a manual dispatch from `main` naming the tag
  (`gh workflow run release.yml -f tag=vX.Y.Z -f dry_run=false`).
  The tagged commit must be on `main`, and auto-tag only tags `main`.
- Fixed: doubled word in the LICENSE text.
- Dry runs now verify `kakuzu` and `kakuzu-macros` together, so they
  pass before the first release.
- Package metadata: `LICENSE`, README and repository links for
  `kakuzu-macros`; docs.rs builds `kakuzu` with all features.
- Fixed: the MSRV 1.88 build failed on a fresh dependency resolve. The
  workspace now uses resolver 3 (prefers `rust-version`-compatible
  releases), with extra dev-only version caps for the benchmark's
  Actix-web tree.

No releases yet. Features below are on `main`, unpublished.

### Security

- `static_files` no longer serves hidden paths by default (#69): any
  request whose decoded path has a component starting with `.`
  (`/.env`, `/.git/config`, `/sub/.hidden`, `/%2eenv`), or whose
  symlink target resolves to one, falls through to normal routing.
  New `StaticFiles::dotfiles(true)` opts back in (e.g. `.well-known/`).

### Performance

- `static_files` streams files from disk in 64 KiB chunks instead of
  reading them whole into memory (#76), and adds a weak `ETag`
  (length + mtime) and `Last-Modified`, `304 Not Modified` for
  `If-None-Match` / `If-Modified-Since`, `Accept-Ranges: bytes`, and
  single-range `Range` requests (`206`, `416` with `Content-Range:
  bytes */len`; `If-Range` honored for HTTP dates). Multi-range and
  malformed `Range` headers are ignored (full `200`). No public API
  change. Precompressed `.br`/`.gz` siblings are not part of this
  change.

### Performance (#60 hotspot 3)

- Single-pass response assembly: the `Response` header map is moved
  into the wire `http` response instead of being rebuilt header by
  header; `&str`/`&String` HTML bodies copy straight into `Bytes`
  via the new defaulted `IntoHtml::into_html_bytes`, and the new
  `html_static` builders (`Response`/`Context`/`StatusBuilder`)
  serve `'static` literals with no body copy at all. Additive only;
  no existing API changes.

### Phase 1: core

- App/Router with static, `:param`, and `*wildcard` routes (matchit)
- Context (params, query, headers), text/json/html/status/redirect
  responses, one Error type with JSON error bodies
- Boxed handlers with readable compiler errors (trybuild tests)
- hyper TCP server: HTTP/1.1 and HTTP/2, graceful shutdown

### Phase 2: real apps

- Onion middleware + Next, router-local middleware, nested routers
- JSON/text/form body parsing with size limits, shared state
- Built-in logger, CORS, static files middleware; cookies

### Phase 3: fullstack

- Element component model with escaping-by-default rendering
- `html!` macro (kakuzu-macros), server-rendered pages via `c.html`
- Layout/metadata, built-in UI components, default stylesheet and
  theming, JS-free forms (Post/Redirect/Get)
- `examples/fullstack.rs` guestbook app

### Phase 4: tooling

- `kakuzu new` (api and fullstack templates), `kakuzu dev` (rebuild
  and restart on change), `kakuzu build` (release binary to dist/)

### Phase 5: extras

- Validation trait and `body_json_validated`
- Server-sent events, WebSockets (feature-gated, on by default)
- In-process test client (`app.request`)
- Client islands: Counter-only island + JS runtime, inert without
  JS (see `docs/islands-spike.md`)
- Tower compatibility layer behind the `tower-compat` feature

### Phase 6: launch (partial)

Shipped:

- Benchmarks vs Axum and Actix-web with method and caveats
  (`docs/benchmarks.md`, PR #52 for Axum; #56 for Actix-web)
- Migration guides from Next.js, Hono, and Express, plus
  `docs/rust-concepts.md` (PR #52)
- Release checklist (`docs/release.md`, PR #52)
- Marketing site home page (PR #49), live components gallery
  (PR #53, closes #41), getting-started page (PR #54), and docs
  landing page (PR #55, closes #45)

Outstanding:

- #44: first release (the checklist exists; publishing and its
  license/MSRV confirmations are still open)

### Marketing site

- `kakuzu-site` workspace app: home (PR #49), components gallery
  (PR #53), getting-started (PR #54), and docs landing (PR #55)
  pages built with Kakuzu itself.

### Release automation (unpublished)

- `.github/workflows/release.yml`: `v*` tag pushes verify the tag
  against the Cargo.toml versions, re-run the CI gates (stable +
  MSRV 1.88), and publish `kakuzu-macros` then `kakuzu` to crates.io;
  manual dispatches default to a dry run. Real publishing needs the maintainer-managed `CARGO_REGISTRY_TOKEN`
  secret — see `docs/release.md`.
