# kakuzu.server (Blood)

Blood-native Kakuzu server scaffold. Status: scaffold only, not feature-parity.

## Install / use

Users install **Kakuzu** only. Do not require a separate Blood install for normal use.
Blood is the implementation language for Kakuzu's Blood-native core; toolchain setup is
for Kakuzu developers working on this repo, not end users.

## Direction

- Kakuzu is Blood-only (no new Rust implementation).
- No user-written JavaScript in apps built with Kakuzu.
- SSR HTML by default; islands hydrate via framework-owned loader (wasm).
- TLS terminates behind a reverse proxy until a PQ-capable TLS binding is audited.
- PQ target: TLS 1.3 hybrid `X25519MLKEM768` by default (see `../../docs/blood-security-pq.md`).

## Current adapter

`src/main.blood` provides pure HTTP parsing/formatting helpers (request line parsing,
status text, response formatting). It does not open sockets yet.

`pkg/http` blocker (Blood 0.0.25): I probed adding an `http` pkg dependency in a
temporary package, but the dependency syntax/availability is not confirmed for this
toolchain version and I did not modify this package's manifest/lock. A real socket
adapter should be wired once `pkg/http` (or the supported net package) is confirmed
without breaking the lock.

## Dev

```sh
export PATH="$HOME/.blood/bin:$PATH"
cd blood/server
blood test
blood check
```

## Notes

Blood 0.0.26 is pre-alpha. Crypto/TLS packages are unaudited. Do not claim production TLS.
