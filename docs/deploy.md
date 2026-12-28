# Deploying a Kakuzu app (alpha)

A Kakuzu app is a long-running Rust server binary. It listens on a TCP port and
serves HTTP. Deploy it anywhere that can run a long-lived process.

## What `kakuzu build` produces

Run this inside your app (a directory with `Cargo.toml`):

```sh
kakuzu build
```

It builds the release binary and copies the deploy artifact into `dist/`:

```text
dist/
  <your-app>      # release binary
  assets/         # copied only if your project has an assets/ directory
```

Run it locally:

```sh
./dist/<your-app>
```

Scaffolded apps read the `PORT` environment variable (default `3000`), the same
convention used by `kakuzu dev`. If your app calls `app.listen(...)` with a
fixed port, use that port instead or read `PORT` yourself.

```sh
PORT=8080 ./dist/<your-app>
```

Deploy the binary (and `assets/` when present) together. If your app serves
files from `assets/`, keep that directory next to the binary or run the binary
from the app root so relative paths resolve the same way they did in
development.

## Option 1: run the binary

On a VM or any machine with a compatible OS/architecture:

1. Build on a matching target (or cross-compile):

   ```sh
   kakuzu build
   ```

2. Copy `dist/` to the server.
3. Run the binary with a process manager (`systemd`, `supervisord`, etc.) and
   set `PORT`.

Example `systemd` unit:

```ini
[Unit]
Description=Kakuzu app
After=network.target

[Service]
Type=simple
WorkingDirectory=/srv/my-app
ExecStart=/srv/my-app/my-app
Environment=PORT=3000
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

Put the binary at `/srv/my-app/my-app` (and copy `assets/` to `/srv/my-app/assets/`
when used).

## Option 2: Docker

See [`examples/deploy/Dockerfile`](../examples/deploy/Dockerfile) for a
copy-paste starting point. Copy it to your app root as `Dockerfile`, then:

```sh
docker build -t my-kakuzu-app .
docker run --rm -p 3000:3000 -e PORT=3000 my-kakuzu-app
```

The example uses a multi-stage Rust build and a small Debian runtime image.
Replace `my-app` in the Dockerfile with your package name (the `[package] name`
in `Cargo.toml`, which is also the binary name `kakuzu build` prints).

Scaffolded apps depend on Kakuzu via git until crates.io publish, so the Docker
build needs git and network access.

## Reverse proxy

Run the Kakuzu binary on a private port and put a reverse proxy in front for
TLS and public traffic.

Caddy (`Caddyfile`):

```caddyfile
app.example.com {
    reverse_proxy localhost:3000
}
```

Nginx:

```nginx
server {
    listen 443 ssl;
    server_name app.example.com;

    location / {
        proxy_pass http://127.0.0.1:3000;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }
}
```

## Vercel and serverless hosts

Vercel is not a fit for a long-running Kakuzu server binary. A Kakuzu app is a
persistent process that listens on a port; Vercel deploys static sites and
short-lived serverless functions.

Use a host that runs long-lived processes or containers instead: a VPS with a
process manager, Fly.io, Railway, Render, a container service, or similar.

(The Kakuzu marketing site in this repo is a separate case; it is not a
deployment target for your Kakuzu app.)
