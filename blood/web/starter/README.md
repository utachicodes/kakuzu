# starter

```sh
blood run     # http://localhost:3000
blood test
blood run -- check    # also tries every query a page runs
```

- `src/main.blood`: routes
- `src/pages.blood`: pages
- `src/notes.blood`: a form, a table and a list that updates while it is open
- `public/site.css`: the look. Files here are served only when `main.blood` names them.
- `app.db`: accounts and notes, created on first start. Do not commit it. Back it up with
  `sqlite3 app.db ".backup copy.db"`: new data waits in `app.db-wal`, so a copy of `app.db` alone can miss some.

For French or another time zone, turn on the two lines at the top of `build` in `src/main.blood`.

It works in Chrome, Firefox and Safari on your own computer.

To ship it, run `blood build -o ./starter-app --release`. Copy the program and `public/` to the
server, start it there with `PORT` and `SITE_URL` set, and put a proxy that does HTTPS, such as Caddy, in front.

Letters are printed in the terminal until you set `SMTP_URL='smtps://user:password@smtp.example.com'`,
`MAIL_FROM='My app <hello@example.com>'` and `SITE_URL='https://example.com'`.

Kakuzu is early pre-alpha and nobody has audited it. Do not trust it with anything you cannot lose.
