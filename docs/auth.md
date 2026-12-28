# Auth primitives

Kakuzu ships small auth primitives, not a full auth provider. The app owns
user storage, password hashing, session storage, token generation, and
authorization rules.

## Session cookie helpers

`SessionCookie` shapes and reads a session-id cookie using Kakuzu's
existing cookie primitives.

```rust
use kakuzu::prelude::*;

let session = SessionCookie::new("sid")
    .secure(true)            // enable in production (HTTPS)
    .same_site(SameSite::Lax);

async fn login(c: Context, session: SessionCookie) -> Result<Response> {
    let session_id = "app-generated-random-id".to_string();
    c.text("ok").cookie(session.make(session_id))
}

async fn me(c: Context, session: SessionCookie) -> Result<Response> {
    let session_id = session.require(&c)?; // 401 when missing
    c.text(format!("session={session_id}"))
}

async fn logout(c: Context, session: SessionCookie) -> Result<Response> {
    c.text("bye").cookie(session.clear())
}
```

Defaults are conservative for local development: `HttpOnly`, `SameSite=Lax`,
`Path=/`, no `Domain`, no `Max-Age`, and `Secure` off. Set `secure(true)`
in production.

Limits:
- no session ID generation (use a cryptographically secure random source)
- no server-side session store
- no signing/encryption of session IDs
- no user model or password hashing

## CSRF helper

`CsrfConfig` implements a double-submit CSRF check for cookie-authenticated
form posts. It compares a cookie token with a submitted token from a form
field (`csrf_token` by default) or the `X-CSRF-Token` header using
constant-time equality.

```rust
use kakuzu::prelude::*;

let csrf = CsrfConfig::new().cookie_secure(true);

async fn form(c: Context, csrf: CsrfConfig) -> Result<Response> {
    let token = "app-generated-random-token";
    c.html("<form method='post'><input type='hidden' name='csrf_token' value='...'></form>")
        .cookie(csrf.token_cookie(token))
}

async fn submit(c: Context, csrf: CsrfConfig) -> Result<Response> {
    csrf.verify(&c)?; // 403 when missing or invalid
    c.text("ok")
}
```

Limits:
- no token generation (use a cryptographically secure random source)
- no per-request/per-form token storage or rotation policy
- double-submit is a primitive; evaluate whether it fits your threat model
- cookie is not `HttpOnly` by default so apps can read it for fetch-based
  forms; set `cookie_http_only(true)` for plain HTML-only form posts

## Auth middleware shape

`require_session` is a small middleware that rejects requests without a
session cookie. It does not load a user.

```rust
use kakuzu::prelude::*;

let mut app = App::new();
let session = SessionCookie::new("sid").secure(true);
app.middleware(require_session(session.clone()));
app.get("/dashboard", move |c: Context| {
    let session = session.clone();
    async move {
        let session_id = session.require(&c)?;
        // Load the user/session record from your own store here.
        c.text(format!("session={session_id}"))
    }
});
```

For real authentication, combine these primitives with:
- secure random session/token generation
- server-side session storage and expiry
- password hashing or an external identity provider
- explicit authorization checks per route/resource
