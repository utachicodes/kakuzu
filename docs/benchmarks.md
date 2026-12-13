# Benchmarks

Measured 2026-12-13 on an Apple M3 Pro (arm64, macOS), rustc 1.100.1,
release profile. One sequential keep-alive connection on loopback,
same client code for all three frameworks, Criterion with 20 samples,
5 second measurement time, 1 second warmup per benchmark.

Frameworks: Kakuzu (this repo), Axum 0.8.9, and Actix-web 4.17.0.
Actix-web is capped below 4.18 in dev-dependencies: Actix-web 4.18 and
later declare `rust-version` 1.89, above this crate's 1.88 MSRV, and
several Actix crates are capped at their last 1.88-compatible releases
for the same reason (see `Cargo.toml`). These numbers are therefore
for Actix-web 4.17.0, not the latest 4.x.

Reproduce with:

```sh
cargo bench --bench perf
```

Routes measured:

- `GET /` returning JSON `{"hello":"world"}`
- `GET /page` returning a small static HTML string

The client reuses one TCP connection and reads each response by
`Content-Length`. That measures framework overhead per request on a
single connection. It does not measure connection churn, multi-core
saturation, or TLS. Treat the absolute numbers as this-machine
numbers and the ratios as the signal.

Actix-web serves both routes through the same client without issue:
its JSON and string-body responses carry a `Content-Length`, which
the client requires. All three servers are spawned on the same
multi-thread Tokio runtime with their default worker counts.

| Route | Framework | Mean time | Approx req/s (1 conn) |
| --- | --- | --- | --- |
| JSON | Axum 0.8.9 | 37.568 µs (CI 32.491 to 42.944) | 26,618 |
| JSON | Actix-web 4.17.0 | 42.016 µs (CI 36.990 to 47.074) | 23,800 |
| JSON | Kakuzu | 44.381 µs (CI 36.722 to 50.275) | 22,532 |
| Page | Actix-web 4.17.0 | 37.049 µs (CI 31.778 to 43.598) | 26,991 |
| Page | Axum 0.8.9 | 43.346 µs (CI 36.553 to 53.456) | 23,070 |
| Page | Kakuzu | 55.849 µs (CI 45.800 to 70.057) | 17,905 |

By mean time on this run Kakuzu was slowest on both routes: 18 percent
slower than Axum and 6 percent slower than Actix-web on JSON, and
29 percent slower than Axum and 51 percent slower than Actix-web on
the page route. The confidence intervals overlap across all three
frameworks on JSON, and between Kakuzu and Axum on the page route,
but not between Kakuzu and Actix-web on the page route. The JSON gaps
sit near the design target of within 10 to 15 percent of Axum; the
page-route mean gaps exceed it. With intervals this wide, this single
run does not settle either question — rerun on an idle machine before
quoting these numbers elsewhere.

Criterion reported outliers in this run: 2 of 20 samples each (high
mild) for Actix-web JSON and page, 1 (high mild) for Kakuzu page, and
2 for Axum page (1 high mild, 1 high severe); none for Kakuzu or Axum
JSON.

This run was taken on a shared dev machine with other background work
running; an earlier attempt the same day was discarded outright for
heavy unrelated load. Absolute times here are well above an earlier
2026-12-13 run against Axum only (PR #52), which measured about
24 µs on both routes with tight intervals. That gap is mostly
machine state, not code, and it is why the absolute numbers above
should be treated as this-machine, this-run numbers only: expect
both absolutes and ratios to shift between runs.

Not measured: connection churn, concurrent clients, TLS, and
hardware other than the machine above.
