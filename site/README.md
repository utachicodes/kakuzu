# Kakuzu marketing site

The marketing website, coded with Kakuzu itself (dogfooding).
Pages land one PR at a time; each merge keeps main deployable.

## Run

```sh
cargo run -p kakuzu-site
```

Listens on `0.0.0.0:$PORT` (default 3000).

## Pages

- `/` home (this page, first PR)
- `/assets/kakuzu.css` combined default + site stylesheet

Next pages (separate PRs, tracked in issue #45): components
gallery, getting started, docs landing.
