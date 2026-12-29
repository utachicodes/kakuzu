# Kakuzu on Blood

A web framework that renders HTML and sends the browser no JavaScript.
Early pre-alpha: it works, and it will change.

- `kakuzu/` is the framework: routes, templates, safe headers, serve and export.
- `hello/` is the smallest app, used by the benchmark. `starter/` is what a new app looks like, with accounts and private notes.
- `site/` is https://kakuzu.utachi.website, a Kakuzu app. Its only dependency is `kakuzu`.

## Make an app

```sh
curl -fsSL https://blood-lang.org/install.sh | sh -s -- --version 0.0.26
curl -fsSL https://kakuzu.utachi.website/new.sh | sh -s my-app
cd my-app && blood run     # http://localhost:3000
```

You get `starter/`: a home page, sign up, sign in, private notes and tests.
`site/public/new.sh` is the script. It pins the Kakuzu commit it downloaded.

A built app has four commands: `serve` (the default), `check`, `routes` and `export DIR`.
To run this website instead, clone the repository and use `blood run` in `blood/web/site`.

## Write an app

```blood
fn home(move r: kakuzu.Request) -> kakuzu.Response {
    let name = "<b>Ada</b>"
    kakuzu.page(kakuzu.view"<h1>Hello $name</h1>")
}

pub fn main() fails { std.sys.IoError, kakuzu.Stopped } {
    provide { std.sys.Host } {
        let app = kakuzu.app()
        app.get("/", home)
        app.run()?
    }
}
```

## Accounts

```blood
fn sign_in(move r: kakuzu.Request) -> kakuzu.Response {
    kakuzu.sign_in(r.form("email"), r.form("password"), "/account")
}

app.sign_in_page("/login")
app.require_user("/account")       // this path and everything under it
app.post("/login", sign_in)

// in main, instead of app.run()
provide { kakuzu.Host } { build().run_with_database("app.db")? }
```

Handlers say what should happen: `sign_up`, `sign_in`, `change_password`, `send_reset`, `reset_password`,
`send_confirm`, `confirm_email`, `change_email` or `sign_out`.
The server does it and goes to the path you gave. A refused form goes back to its own path,
where `r.problem()` says why. `r.user` is whoever is signed in. `starter/` has every page.

- Passwords: at least 12 characters, hashed with Argon2id (19 MiB, 2 passes). `Policy` changes the limits.
- Sessions: 256 random bits in a `__Host-` cookie, 30 days. The database keeps only a SHA-256 of it.
- Changing the password signs out every other device.
- A forgotten password: `kakuzu.send_reset(email, "/reset", "/login")` mails a link to your `/reset` page, and
  `kakuzu.reset_password(r, r.form("next"), "/login")` uses it. The link works once, for 30 minutes. Opening it changes
  nothing, because mail scanners open links too. A reset signs out every device and signs nobody in.
- Asking for a reset gives the same answer whether or not the address has an account. Over 300 requests we could not tell
  them apart by time either. One address gets three of these an hour. More are dropped without a word.
- `kakuzu.sign_up(email, password, "/account", "/confirm")` also mails a link to check that the address is theirs.
  `app.require_confirmed("/mail", "/confirm")` keeps everyone else out of a path. `r.user` has `confirmed`.
- A confirm link works only for whoever is signed in to that account. Otherwise someone could sign up with your address
  and wait for you to confirm it for them. The person must open it in the browser they signed up with, or sign in first.
- `kakuzu.change_email(email, password, "/confirm", "/account")` keeps the old address until the new one answers, then tells
  the old one. Accounts made before this existed count as not confirmed.
- Links start with `SITE_URL`, never with the host a request claims. See [Mail](#mail).
- The accounts tables keep only a hash of a link. The letter itself is in the outbox until it is sent, and SQLite can leave
  its bytes in the file for a while after. Someone who copies the file within those 30 minutes could use the link.
- Ten wrong passwords for one email in 15 minutes block that email until the window passes.
  Someone who knows an email can therefore lock it out for a while.
- Sign-up tells people when an email is taken, so it reveals who has an account.
- Your handlers run on one thread. Passwords are hashed on others: up to four, and one core stays free when there
  is more than one. Pages stay quick while people sign in. With 20 people signing in over and over on one Linux core, a page
  took 0.5 ms. Before this it took 535 ms. `check-accounts.sh` checks that pages do not wait.
- At most 256 passwords wait at once. After that people are asked to try again.
- Safari takes no `Secure` cookie on `http://localhost`. There it gets cookies named `local-…` without it, so you can try your
  app. That stops when `SITE_URL` is set, so set it on a real server.

Nobody outside the project has audited any of this.

### A second step

People can protect their account with a code from an authenticator app. The starter has the pages.

```blood
app.code_page("/code")                                              // whoever gives the right password goes here

kakuzu.start_second_step(r.form("password"), "/account/second-step")   // makes a key
kakuzu.second_step_setup(r, "My app")                                  // shows it: QR code, text, ten recovery codes
kakuzu.confirm_second_step(r.form("code"), "/account/second-step")     // turns it on
kakuzu.enter_code(r.form("code"), "/account")                          // finishes signing in
kakuzu.stop_second_step(r.form("password"), "/account/second-step")
```

- `r.setting_up()` says when to show the key, and `r.user` has `second_step`. `field("code", "Code").code()` is the field.
- Before the code is right nobody is signed in. They have ten minutes, and then start over.
- A code works once, and for about a minute and a half. Each recovery code works once too.
- After ten wrong codes in 15 minutes, or 30 in a day, even a right code has to wait. The owner gets a letter, because only
  someone with the password gets that far.
- Turning it on signs out every other device. A password reset does not turn it off.
- The key is in the database as it is, because the server needs it to check codes. Someone who copies the file has it.
- For a person who lost the phone and the recovery codes:
  `update kakuzu_users set second_on = 0, second_key = '', second_last = 0, second_used = 0 where email = '…'`.
  Make sure first that it is really them.
- A code can be stolen by a fake copy of your site. Passkeys cannot, but browsers offer them only to JavaScript.

### Sign in with GitHub or Google

```blood
app.sign_in_with(.GitHub, "/account")        // where people arrive
```

```html
<a href="/sign-in-with/github">Sign in with GitHub</a>
```

```sh
GITHUB_ID=... GITHUB_SECRET=... GOOGLE_ID=... GOOGLE_SECRET=... SITE_URL=https://example.com ./app
```

That is all of it. Kakuzu answers at both addresses it needs, `/sign-in-with/github` and `/sign-in-with/github/back`.

- Keys from GitHub: Settings, Developer settings, OAuth Apps. Its callback is `https://example.com/sign-in-with/github/back`.
  Keys from Google: Google Cloud console, an OAuth client for a web application, with the redirect address
  `https://example.com/sign-in-with/google/back`. For your laptop use `http://localhost:3000` at the start.
- Without keys a service is off, and the terminal says so.
- Someone new gets an account with the address the service checked. They have no password until they ask for a reset link.
  Changing the address and turning on a second step need one.
- An account with the same address is joined only when both sides checked it. Otherwise the person signs in with
  the password first. That way a stranger who signed up with your address does not get your account.
- Someone who is signed in and follows the link connects the service to their account. The owner gets a letter.
- A second step still counts, whichever way they came in.
- It uses `state`, `nonce` and PKCE. Nothing is stored about someone who left and did not come back.
- Another thread talks to the service, one person at a time, so pages and passwords do not wait for it. If a service is slow,
  others who sign in with a service wait too.
- `GITHUB_URL` is for GitHub Enterprise, and `SIGN_IN_CA` for a certificate of your own.
- There is no button yet to disconnect a service, and no other services.

## Your own data

```blood
app.step("create table notes (id integer primary key, owner integer not null, title text not null, unique (owner, title))")

fn notes(move r: kakuzu.Request) -> kakuzu.Response {
    kakuzu.read(kakuzu.sql"select id, title from notes where owner = ${r.me()}", notes_page, r)
}

fn notes_page(move r: kakuzu.Request, move found: kakuzu.Rows) -> kakuzu.Response {
    kakuzu.page(kakuzu.view"<h1>${found.text(0, "title")}</h1>")
}
```

The database is SQLite, in the file you give `run_with_database`. There is nothing else to install.
New data waits in a second file, `app.db-wal`, so do not copy `app.db` alone while the app runs. This makes a whole copy at
any moment: `sqlite3 app.db ".backup copy.db"`.

- Values in `kakuzu.sql"..."` are sent apart from the statement, so nobody can inject SQL through one.
  A value inside quotes is refused.
- `read` takes one `select`. `read_all` takes several. The next function gets the request and the rows.
- `write([..], "/path")` makes every change or none, then goes to the path. It works only for a submitted
  form, so a link cannot change anything. Add `.if_taken(page, r)` to answer when a `unique` rule says no.
- `app.step` changes the tables. Each step runs once, when the app starts. Edit one that has run and the
  app refuses to start. Add another instead. Back up the file before you deploy one.
- `found.bytes(0, "photo")` reads a `blob`.
- `kakuzu.not_found()` answers with your 404 page when a row is not there.
- A failed query answers 500 and prints the statement, never the values.
- `r.me()` is the id of whoever is signed in, 0 for nobody. Put it in the query. Kakuzu cannot know which rows are private.

One connection does everything, one query at a time. There is no other database and no typed rows:
`found.text(i, "title")` and `found.int(i, "id")` look a column up by name.

## Forms

```blood
fn fields() -> Vec<kakuzu.Field> { [kakuzu.field("title", "Title").required().max(80)] }

kakuzu.form(r, "/notes", fields(), "Save")          // in the page

let checked = (move r).validate(fields())           // when it is submitted
if !checked.ok() { return notes(move checked).with_status(422) }
```

One list of fields makes the form, the browser's checks and the server's checks. A refused form keeps what
was typed, says what is wrong next to each field, ties the message to the field for screen readers and puts
the cursor in the first one to fix.

A field is a line of text until you add `.email()`, `.number(1, 9)`, `.long()`, `.choice([..])`, `.tick()`,
`.date("2026-01-01", "")`, `.password()` or `.new_password()`.
`r.refuse("title", "That is taken.")` adds an error of your own. `.picture()` and `.file()` take files, see below. `r.day("arrival")` reads a date.
Passwords are never sent back to the page.
`starter/src/notes.blood` uses all of this.

## Menus, dialogs, tabs and accordions

```blood
kakuzu.menu("Account", [kakuzu.link_to("Settings", "/settings"), kakuzu.button_to("Sign out", "/signout")])
kakuzu.dialog(r, "Delete all notes", "Delete every note?", body)     // body can hold a form
kakuzu.tabs("Your computer", [("macOS", mac), ("Linux", linux)])
kakuzu.accordion([("Is it free?", yes), ("Why?", because)], "Questions")
```

They are the browser's own popover, `<dialog>`, radio buttons and `<details>`. `check-browsers.mjs` opens the menu and the dialog
in Chromium, Firefox and WebKit: Escape, a click outside, the keyboard, and where the focus goes.

- They bring their own stylesheet, `/kakuzu-controls.css`, 3 KB. Any rule in your CSS wins over it. The classes are
  `kakuzu-menu`, `kakuzu-dialog`, `kakuzu-tabs`, `kakuzu-accordion`, and `kakuzu-open` for the buttons.
- `button_to` sends a form, so use it for anything that changes data. A link must never do that.
- An id is made from the label, so two menus or two dialogs on one page need different labels. `check` says so if not.
- Do not put a menu or a dialog inside a live part. An update would close it, and `check` refuses the id.
- The next page starts with every dialog closed. Put a form that can be refused on a page of its own.
- A screen reader announces tabs as a choice between radio buttons, not as tabs.
- Give an accordion a group name and only one answer stays open. Without one, each opens by itself.
- A menu needs a browser from 2024 or later, and sits in the middle of the screen where `position-area` is missing. A browser
  that does not know `command` opens the dialog without holding back the page behind it. We have not tested old browsers.

## Files people send

```blood
app.allow_upload("/notes", 20)                               // this path takes files, 20 MB for the whole form
app.fit_pictures("/notes", 1600, 480)                        // pictures fit 1600 pixels, with a small copy of 480

kakuzu.field("photo", "Photo").picture()                     // in the list of fields

let photo: Option<Vec<u8>> = match checked.file("photo") { .Some(f) => .Some(f.bytes.clone()), .None => .None }
kakuzu.write([kakuzu.sql"insert into notes (photo) values ($photo)"], "/notes")

kakuzu.picture(found.bytes(0, "photo"))                      // the answer of a route that shows it
```

- Files live in the database, in a `blob` column. They are in your backup too, and deleting the row deletes the picture.
- `.picture()` takes PNG, JPEG, GIF and WebP, up to 5 MB. `.megabytes(8)` changes that. The kind is read from the
  file, not from its name. SVG is refused, because it can hold scripts.
- `fit_pictures` works before your handler runs, on a thread of its own, so pages do not wait. A 12-megapixel test
  picture took a tenth of a second and went from 1 MB to 183 KB. `f.small` holds the small copy.
  - Photos are turned the right way up and keep their color profile. JPEG and WebP photos become JPEG. PNG stays PNG,
    and what you can see through stays so.
  - A copy that would take more bytes is not used. Animations are left alone and get a still small copy.
  - A JPEG may have 52 million pixels, anything else 25 million. More is refused before it is unpacked. Unpacking the
    largest ones takes about 200 MB of memory, one at a time.
- `validate` takes out what the camera wrote: place, time, phone. The pixels are untouched and photos stay the
  right way up. GIF is kept as it is. Skip `validate` and you keep the original.
- `.file()` takes anything and checks nothing but the size. Give it back with `kakuzu.download`, never as a page.
- Over the form's limit, the answer is a plain 413 sent before the file arrives. Give the form more room than its
  fields, so people get the message next to the field instead.
- A large file from another site, or from a stranger on a private path, is also refused before it arrives. On a
  public path anyone can send one. See [Limits](#limits).
- After a refused form people must choose the file again. Browsers do not send it back.
- Put the owner in the query of the route that shows a picture, like any other private row.
- Nothing scans files for viruses. Every view reads the database again.

## Mail

```blood
kakuzu.write([kakuzu.sql"insert into invites (email) values ($email)"], "/team")
    .mail(email, "You are invited", "Hello,\n\nCome in: https://example.com/join")
```

```sh
SMTP_URL='smtps://user:password@smtp.example.com' MAIL_FROM='My app <hello@example.com>' SITE_URL='https://example.com' ./app
```

- The letter is saved in the same step as the change. If one fails, neither happens.
- It waits in a table, `kakuzu_mail`, and another thread sends it. A slow mail server never slows a page, and a
  letter survives a restart.
- When the mail server is away or says "later", it is tried again after 1 minute, then 5, 30, and so on for about two days.
  An address the server says does not exist is given up at once. The reason is printed and kept in `given_up`.
- Without `SMTP_URL` letters are printed in the terminal, links and all. Set it before you deploy.
- A line break in an address or a subject is refused with a 400, so nobody can add headers or send to others.
- If the app dies between sending a letter and noting it, that letter goes twice. Both carry the same id, and many
  mail programs show such a pair once.
- Only text, no HTML and no attachments. Addresses with letters outside ASCII are refused.
- `smtps://` is port 465. `smtp://` is port 587 and is encrypted before anything is said. If the server does not offer that,
  nothing is sent. Only `localhost` may stay unencrypted.
- `SMTP_CA=/path/ca.pem` trusts the certificate of a mail server of your own, and only that.

**Before you rely on it:** the encryption is Blood's own TLS 1.3, which its authors call pre-alpha and unaudited. Your mail
password and every letter depend on it. To avoid it, run a mail relay such as Postfix on the same machine and use
`SMTP_URL=smtp://localhost:25`.

It speaks TLS 1.3 only. On 2026-12-29 it reached Gmail, Outlook, Amazon SES, Resend, SendGrid, Brevo and Fastmail as far as
"please sign in". We have not sent through a paid account. Mailgun and Postmark accept only TLS 1.2, so they do not work.

## Limits

```blood
app.visitor_from("X-Forwarded-For")        // the header your proxy writes the visitor's address in
app.limit(.Post, "/contact", 5, 60)        // five a minute for each person, then 429 and how long to wait
```

- Someone signed in is counted by account. Everyone else is counted by address, IPv6 by its /64.
- Only the part of the header your own proxy wrote is believed. Behind two proxies, say so: `visitor_from("X-Forwarded-For", 2)`.
  Without `visitor_from`, everyone who is signed out counts as one person, and the server says so when it starts.
  Set it only if a proxy always writes that header. People who reach the app directly could make one up.
- Calls are earned back one at a time, not all at the end of the minute. A form from another site does not count.
- Counts live in memory. A restart forgets them, and two servers do not share them. After 100,000 people at once, new
  ones wait.
- Large files on their way share 128 MB, or the size of your largest form if that is more. After that people are asked to
  try again.
- A request has a minute to arrive. In an app that takes files it has one second for every 64 KB of the largest form.
  A sender who goes silent for 20 seconds is dropped.

## Kept pages

A handler sees its request and nothing else. Blood refuses to compile one that reads a clock or a file, or that counts its
visits. So the same request in the same second must give the same page, and Kakuzu makes that page once.

- There is nothing to turn on and nothing to clear. A page is forgotten when the second is over.
- Only pages for visitors who are not signed in are kept. A request with a session, a notice or a form is always answered
  from scratch.
- A page that reads the database is never kept, so nobody sees old data.
- Kept pages take 4 MB at most.
- A template costs time each time it runs, even a tiny one. For a mark that repeats, `kakuzu.trusted("<i></i>".repeat(72))` is
  faster than 72 views. Use it only for markup you wrote yourself.

## Live pages

```blood
fn notes(move r: kakuzu.Request) -> kakuzu.Response {
    kakuzu.page(kakuzu.view"<h1>Notes</h1> ${kakuzu.live("/notes/list")}")
}

app.get("/notes/list", note_list)      // answers with kakuzu.part(...) instead of kakuzu.page(...)
```

The part updates in every open window right after a form changes data. Kakuzu never finishes sending the page.
It sends the new version further down and a stylesheet shows only the newest one that has fully arrived.

- The part's route runs again as the person looking at it. Sign out, and their open pages stop showing it.
- It also runs every 15 seconds, in case something else changed the data. `kakuzu.live("/clock", 1)` asks every second.
- Nothing is sent when nothing changed. Everyone who is signed out shares one query, and so do one person's windows.
- If the server goes quiet for 40 seconds the page says the connection is lost and offers a reload.
- Keep forms people type in outside the part. An update replaces everything in it, focus included.
- For screen readers, put a short part inside `role="status"`. Do not do that with a long list: all of it is read again.
- Use one per page, without ids inside. `check` looks at the part inside its page and says so.

What it costs: the browser shows the page as still loading. Old versions stay in its memory, so a page stops
after 20 MB of them. A part can be 200 KB. After 2,000 open pages, new ones are sent once and do not update.
Search engines and `curl` wait for an end that does not come, so keep live parts off pages they need.
When something follows the part, such as a footer, the page sits in a shadow root: `#links` do not jump, and
CSS that reaches from outside the part to inside it does not match. This needs a browser from 2024 or later.
`check-browsers.mjs` tests this in Chrome, Firefox and WebKit, the engine of Safari: updates, typing, signing out, a dead server
and what a screen reader is given. Nobody has listened to it with a real screen reader yet. Your proxy must not buffer responses and should speak HTTP/2, because
browsers open only six connections to one site over HTTP/1.1.

Measured with 1,000 pages open on an Apple M3 Pro: a change reached all 50 windows of its owner in 22 ms,
the server used 12 MB and 0.2% of one core while idle.

## Languages and time zones

```blood
app.language(.French)
app.time_zone("Africa/Dakar")
```

| Write | Get in English | Get in French |
|---|---|---|
| `r.when(at)`, `r.ago(at)` | 5 minutes ago | il y a 5 minutes |
| `r.date(at)` | 1 January 2027 | 1er janvier 2027 |
| `r.date_and_time(at)` | 1 January 2027 at 09:30 GMT | 1er janvier 2027 à 09:30 GMT |
| `r.count(0, "note")` | 0 notes | 0 note |
| `r.thousands(1234567)` | 1,234,567 | 1 234 567 |

- Kakuzu's own sentences follow too: forms, paging, sign-in problems with `p.message(r.language)`, live pages,
  refusals such as "too many tries", and the letters it writes. Your own words stay as you wrote them.
- Write `<html lang="${r.language.code()}">`, so screen readers use the right voice.
- English and French are what it knows. Without these lines you get English and UTC.
- One language and one time zone for the whole app. Without a script the server cannot see a visitor's time zone.
- `r.day("arrival")` is the moment that day starts in your time zone, and `r.date` gives the same day back.
  In SQL, `date(at, 'unixepoch')` is still UTC.
- Time zones are read from the computer when the app starts, from `TZDIR` or `/usr/share/zoneinfo`. An unknown name
  stops the app. A small Linux image may need its `tzdata` package. Tests that never start the app see UTC.
- `kakuzu.day`, `day_and_time`, `ago`, `when` and `count` are for code without a request. They are always English and UTC.

## The rest of the library

https://kakuzu.utachi.website/library shows each of these with its result.

| Write | Get |
|---|---|
| `kakuzu.markdown(text)` | Safe markup from anyone's Markdown |
| `r.when(at)` | `<time>` that reads "5 minutes ago". `r.ago`, `r.date` and `r.date_and_time` give the words alone |
| `kakuzu.slug(title)` | `creme-brulee-again` |
| `r.count(n, "note")`, `r.thousands(n)`, `kakuzu.shorten(text, 80)` | `3 notes`, `1,234,567`, text cut between words |
| `kakuzu.qr(text, "What it is for")` | A QR code drawn in the page, up to 2,331 bytes of text |
| `let p = r.paging(20)` | `p.size` and `p.skip()` for the query, `p.links(total)` for the page |
| `.saying("Note saved.")` | A sentence the next page shows once, with `kakuzu.notice(r)` |
| `kakuzu.csv(found, "notes.csv")` | A spreadsheet to download. `download` sends any other file |
| `kakuzu.json(value)`, `r.json()` | JSON out, and in with its types checked |

- A moment is seconds since 1970, what SQLite calls `unixepoch()`. `r.now` is when the request arrived.
  `r.now` is 0 in tests and exported pages unless you set it.
- Markdown is GitHub's kind. HTML in it is shown as text. Its headings start at `<h2>`. Pictures from other
  sites do not load, because the content policy refuses them.
- `slug` keeps Latin letters and digits only. A title in Arabic or Chinese gives an empty one.
- `when` inside a live part changes as time passes, so the part is sent again about once a minute at first.
- A notice travels in a cookie for up to a minute. The person can read and change it, so put nothing secret in it.
- `csv` puts a `'` before text that starts with `=`, `+`, `-` or `@`, so a spreadsheet does not run it. Excel
  may show accents wrongly unless you import the file as UTF-8.

## Check

`./app check` opens every page, signed out and signed in, and lists what is wrong. `export` runs it first
and stops if there is anything. In a test, write `assert build().check() == []`.

It finds:

- links, images, stylesheets and forms that point at a path nothing answers, and `#links` with no target
- images without `alt`, fields without a label, pages without a title, a language or exactly one `<h1>`
- skipped heading levels, repeated ids and scripts

In an app with a database it also builds the tables in memory from your steps and runs every query behind
every page, with no rows and with one. A misspelled table or column is found before anyone visits. It does
not try `write`, and it sees a wrong column name only when you read it with `text`.

It does not follow links to other sites, judge colours or read alt text. Pages with `{parameters}`
need real data: use `check_page` in a test. Passing it does not make a page accessible. Failing it means it is not.

## What is safe by default

- Template holes are escaped for where they land: text, attribute, link or CSS.
  `kakuzu.trusted` turns that off for one string. Never give it user input.
- Every response carries a content policy with `script-src 'none'`, plus the headers in `security_headers()`.
- A form sent from another site is refused, on every POST. The browser's `Sec-Fetch-Site` and `Origin` headers decide, so forms need no token.
- `kakuzu.redirect` only goes to paths on the same site.
- Each file is served at one named path. URLs never map onto folders.

## What is missing

No native windows. There will be no interactive islands: browsers cannot start WebAssembly without JavaScript, and Kakuzu sends
none. Build a drawing tool or a game with something else. SQLite is the only database.
Handlers get the path, parameters, form, query string and user, not request headers.
There is no TLS: put a proxy in front. Blood's own cryptography is unaudited.

Post-quantum key exchange on the website (`X25519MLKEM768`) comes from its host. Check it with:

```sh
openssl s_client -connect kakuzu.utachi.website:443 -groups X25519MLKEM768 -brief </dev/null
```

## Numbers

Measured 2026-12-29 with Blood 0.0.26 on an Apple M3 Pro, release build, one process, loopback.

| Measure | Result |
|---|---|
| Resident memory after 60,000 requests for `/` | 4.1 MB |
| Requests per second (`ab`, keep-alive, 32 connections), `/`, 19 KB of HTML | about 80,000 |
| The same when every page has to be built | about 9,800 |
| Site program size | 2.8 MB |

The first number is a crowd on one page: see [Kept pages](#kept-pages). The second is what people who are signed in get, and
a longer page makes it lower. `bench/frameworks` compares servers with a faster client.

```sh
blood build site.main -o site-bin --release && PORT=8080 ./site-bin &
ab -k -n 60000 -c 32 http://localhost:8080/
ps -o rss= -p $!
ab -k -n 60000 -c 32 -C __Host-session=x http://localhost:8080/   # a page for someone with a session is always built
```

## Before you push

```sh
blood test
./check-new.sh            # makes a new app from your last commit, then uses it as a visitor, an attacker and a bad mail server
./check-site.sh --write   # refreshes site/dist, which the host serves
```
