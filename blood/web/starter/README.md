# starter

```sh
blood run     # http://localhost:3000
blood test
```

- `src/main.blood`: routes
- `src/pages.blood`: pages
- `public/site.css`: the look. Files here are served only when `main.blood` names them.
- `app.db`: accounts, created on first start. Back it up. Do not commit it.

To ship it, run `blood build -o ./starter-app --release`. Copy the program and `public/` to the
server, start it there with `PORT` set, and put a proxy that does HTTPS, such as Caddy, in front.

Kakuzu is early pre-alpha and nobody has audited it. Do not trust it with anything you cannot lose.
