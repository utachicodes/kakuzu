# Kakuzu marketing site

The marketing website, coded with Kakuzu itself (dogfooding).
Pages land one PR at a time; each merge keeps main deployable.

## Run

```sh
cargo run -p kakuzu-site
```

Listens on `0.0.0.0:$PORT` (default 3000).

## Pages

- `/` home
- `/components` live gallery of every built-in component
- `/getting-started` clone, run, scaffold, first route and page
- `/docs` guide index (migrations, concepts, benchmarks, design)
- `/assets/kakuzu.css` combined default + site stylesheet
- `/assets/kakuzu-islands.js` islands runtime (Counter)

Next pages (separate PRs, tracked in issue #45): components
gallery, getting started, docs landing.
