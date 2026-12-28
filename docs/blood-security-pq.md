# Kakuzu (Blood) security and post-quantum TLS plan

Date: 2026-12-28
Status: design direction (founder-requested). Not an audit. Not a claim of "perfect" security.

## Direction

- Kakuzu is Blood-only (no Rust implementation for new work).
- Kakuzu must be safe by default: secure transport, secure headers, strict parsing, least privilege.
- Transport security target: TLS 1.3 with post-quantum hybrid key agreement by default.

## Reality check (must stay explicit)

- Rolling our own TLS or crypto primitives would be unsafe. We will not invent new crypto.
- "Perfect" is not a verifiable state. The goal is: conservative design, proven primitives, small attack surface, tests/fuzzing, and external audit before production claims.
- Blood 0.0.25 is pre-alpha; its built-in crypto/TLS packages are marked early/unaudited in the Blood skill. They are not a production security base.
- Until a PQ-capable TLS stack is wired and audited, production deployments run behind a reverse proxy (Caddy/nginx) configured for TLS 1.3 + PQ hybrid.

## PQ TLS target

Default handshake (hybrid, not PQ-only):

- Key agreement: `X25519MLKEM768` (hybrid). Rationale: keeps classical security if ML-KEM has an issue, and adds PQ resistance against harvest-now-decrypt-later.
- Fallback (only when peer lacks hybrid): `X25519` (classical) with an explicit opt-in/config; no silent downgrade for Kakuzu's default server profile.
- TLS version: 1.3 only by default. TLS 1.2 disabled by default; 1.0/1.1 never.
- Cipher suites (TLS 1.3): `TLS_AES_128_GCM_SHA256`, `TLS_AES_256_GCM_SHA384`, `TLS_CHACHA20_POLY1305_SHA256`.
- Signatures/certs: ECDSA P-256 / Ed25519 for now; add PQ/hybrid signatures when ecosystem support is stable. (PQ key agreement is the urgent HNDL mitigation; PQ signatures are a separate migration.)
- QUIC/HTTP3: same TLS 1.3 PQ hybrid policy when enabled.

## Implementation strategy

1. **Do not implement TLS in pure Blood first.** Bind to an audited C TLS stack through Blood FFI.
2. Preferred base: a PQ-capable, audited/actively maintained stack (evaluate BoringSSL, aws-lc, or OpenSSL 3.x + oqs provider; pick one and pin version/checksum).
3. Expose a small Blood API owned by Kakuzu (no raw unsafe surface in app code):

```blood
let tls = kakuzu.tls.Server.new(
  kakuzu.tls.Config {
    cert_pem: "cert.pem",
    key_pem: "key.pem",
    min_version: .Tls13,
    kex: [.X25519MlKem768, .X25519], // ordered; hybrid first
    require_hybrid: true,
    alpn: ["h2", "http/1.1"],
  }
)
app.listen_tls("0.0.0.0:443", tls)?
```

4. Verify peer certs by default for client connections; system/root store explicit.
5. mTLS optional: `client_auth: .Require(cert_store)`.
6. Secret handling: keys in files/env/secret manager; never logged; zeroize where possible.

## HTTP/app security defaults (Kakuzu)

- HSTS (configurable, off on localhost dev).
- Secure default headers: `Content-Security-Policy` opt-in builder, `X-Content-Type-Options: nosniff`, `Referrer-Policy`, frame/permissions policy helpers.
- Strict request limits: header/body read timeouts, max body size, max connections, max WS message size.
- No silent TLS downgrade; no mixed-content helpers.
- CSRF protection for cookie-auth forms; cookies `Secure`, `HttpOnly`, `SameSite=Lax` by default.
- Constant-time secret comparisons for tokens/signatures.
- Structured errors; no secret/stack leak to clients.

## Verification (required before any "ready" claim)

- Unit/integration tests for handshake policy, downgrade refusal, cert validation, limits, and header behavior.
- Fuzz parsers (HTTP, headers, multipart, WS frames).
- Interop tests with curl/browsers/openssl s_client for hybrid negotiation.
- Load/slowloris tests for timeouts and caps.
- Dependency pinning + checksums + SBOM.
- Third-party security audit before production TLS claims.

## Immediate next steps

1. Build Blood Kakuzu server core API (HTTP/1.1 first) with the security defaults that do not require custom crypto.
2. Add a `kakuzu.tls` interface + reverse-proxy deployment guide (works now).
3. Prototype PQ hybrid TLS via FFI binding to the selected audited stack.
4. Add handshake-policy tests and interop matrix.
5. Only after audit: document "production TLS supported".
