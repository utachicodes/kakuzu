# Benchmarks

Measured 2026-12-13 on an Apple M3 Pro (arm64, macOS), rustc 1.100.1,
release profile. One sequential keep-alive connection on loopback,
same client code for both frameworks, Criterion with 20 samples,
5 second measurement time, 1 second warmup per benchmark.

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

| Route | Framework | Mean time | Approx req/s (1 conn) |
| --- | --- | --- | --- |
| JSON | Axum 0.8.9 | 24.250 µs (CI 23.873 to 24.654) | 41,237 |
| JSON | Kakuzu | 24.431 µs (CI 24.371 to 24.510) | 40,932 |
| Page | Axum 0.8.9 | 24.736 µs (CI 24.518 to 24.945) | 40,427 |
| Page | Kakuzu | 24.812 µs (CI 24.698 to 24.956) | 40,303 |

Kakuzu was 0.8 percent slower on JSON and 0.3 percent slower on the
page route by mean time, with overlapping confidence intervals. That
is inside the design target of within 10 to 15 percent of Axum and
close to noise for this setup. Criterion reported mild outliers in
some runs (2 to 3 of 20 samples). Rerun before quoting these numbers
elsewhere.

Not measured yet: Actix-web (planned, add a third server to
`benches/perf.rs` with the same client), connection churn,
concurrent clients, and hardware other than the machine above.
