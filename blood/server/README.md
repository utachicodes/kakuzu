# kakuzu.server (Blood)

Blood-native Kakuzu server scaffold. Status: scaffold only, not feature-parity.

## Direction

- Kakuzu is Blood-only (no new Rust implementation).
- No user-written JavaScript in apps built with Kakuzu.
- SSR HTML by default; islands hydrate via framework-owned loader (wasm).
- TLS terminates behind a reverse proxy until a PQ-capable TLS binding is audited.
- PQ target: TLS 1.3 hybrid `X25519MLKEM768` by default (see `../../docs/blood-security-pq.md`).

## Dev

```sh
export PATH="$HOME/.blood/bin:$PATH"
cd blood/server
blood test
blood check
blood lint
```

## Notes

Blood 0.0.25 is pre-alpha. Crypto/TLS packages are unaudited. Do not claim production TLS.
