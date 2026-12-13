# Coming from Hono

Your mental model carries over. The syntax changes are mechanical.

## Basics

Hono:

```ts
app.use(logger());
app.get("/", (c) => c.text("Hello!"));
app.get("/users/:id", (c) => c.json({ id: c.req.param("id") }));
```

Kakuzu:

```rust
app.middleware(logger());
app.get("/", |c: Context| async move { c.text("Hello!") });
app.get("/users/:id", |c: Context| async move {
    let id: u32 = c.param("id")?;
    c.json(json!({ "id": id }))
});
```

## Mapping

| Hono | Kakuzu |
| --- | --- |
| `app.use(mw)` | `app.middleware(mw)` (`use` is a Rust keyword) |
| `c.req.param("id")` | `c.param("id")?` (typed, parse errors are 400) |
| `c.req.query("page")` | `c.query("page")?` |
| `await c.req.json()` | `c.body_json().await?` |
| `c.json(obj)` | `c.json(obj)` |
| `c.status(201).json(obj)` | `c.status(201).json(obj)` |
| `c.redirect(url)` | `c.redirect(url)?` |
| `app.route("/api", subApp)` | `app.route("/api", router)` |
| `throw new HTTPException(404)` | `Err(Error::not_found("..."))` or `?` |
| `c.set("x", v)` / `c.get("x")` | `App::with_state` + `c.state::<T>()?` |

## Middleware

The onion model is the same. `next.run(c).await` runs the rest of
the chain and returns `Result<Response, Error>`:

```rust
app.middleware(|c: Context, next: Next| async move {
    let start = Instant::now();
    let res = next.run(c).await;
    println!("took {:?}", start.elapsed());
    res
});
```

## Errors

There is no `throw`. Return `Err(...)` or use `?`; the framework
converts errors to `{"error": "message"}` JSON with the right
status. 5xx details stay server-side.
