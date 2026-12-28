# Kakuzu on Blood

A web framework that renders HTML and sends the browser no JavaScript.
Early pre-alpha: it works, and it will change.

- `kakuzu/` is the framework: routes, templates, safe headers, serve and export.
- `site/` is https://kakuzu.utachi.website, a Kakuzu app. Its only dependency is `kakuzu`.

## Run the site

```sh
curl -fsSL https://blood-lang.org/install.sh | sh   # Blood 0.0.25
cd blood/web/site
blood run                                           # http://localhost:3000
```

A built app has three commands: `serve` (the default), `routes` and `export DIR`.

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

## What is safe by default

- Template holes are escaped for where they land: text, attribute, link or CSS.
  `kakuzu.trusted` turns that off for one string. Never give it user input.
- Every response carries a content policy with `script-src 'none'`, plus the headers in `security_headers()`.
- `kakuzu.redirect` only goes to paths on the same site.
- Each file is served at one named path. URLs never map onto folders.
- `export` stops if a page has a script element or a `javascript:` link.

## What is missing

No auth, sessions, CSRF, form parsing, database layer, islands or native windows.
Handlers get the path, parameters and body, not request headers or the query string yet.
There is no TLS: put a proxy in front. Blood's own cryptography is unaudited.

Post-quantum key exchange on the website (`X25519MLKEM768`) comes from its host. Check it with:

```sh
openssl s_client -connect kakuzu.utachi.website:443 -groups X25519MLKEM768 -brief </dev/null
```

## Numbers

Measured 2026-12-28 on an Apple M3 Pro, release build, one process, loopback.

| Measure | Result |
|---|---|
| Resident memory after 60,000 requests for `/` | 3.4 MB |
| Requests per second (`ab`, keep-alive, 32 connections) | about 33,600 |
| Site program size | 0.9 MB |

`ab` uses one thread and is probably the limit here. This is not a comparison with other servers.

```sh
blood build site.main -o site-bin --release && PORT=8080 ./site-bin &
ab -k -n 60000 -c 32 http://localhost:8080/
ps -o rss= -p $!
```

## Before you push

```sh
blood test
./check-site.sh --write   # refreshes site/dist, which the host serves
```
