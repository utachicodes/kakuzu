# Security policy

Kakuzu is early pre-alpha. Do not use it to protect anything that matters yet.

## Report a vulnerability

Please do not put details in a public issue.

1. Open the repository's **Security** tab and choose **Report a vulnerability**.
2. If that button is missing, open an issue titled "Security contact" with no details, and we will arrange a private channel.

Tell us what you did, what happened, and which commit you used. A request or a short program that reproduces it helps most.

## What is supported

Only the latest commit on `main`. There are no released versions to patch.

## What counts

- Input that gets past template escaping in `kakuzu.view`
- A redirect that leaves the site, or a file served that was never registered
- Missing or weakened security headers
- A request that crashes the server or makes it use unbounded memory
- Problems in the Rust version: cookies, CORS, WebSockets, static files, timeouts

`kakuzu.trusted` with user input is a mistake in the app, not in Kakuzu.

## What we do not claim

- Kakuzu has had no outside audit.
- It has no TLS of its own. Put a proxy in front of it.
- Post-quantum key exchange on kakuzu.utachi.website comes from the host.
- Blood, the language underneath, says its own cryptography is unaudited.
