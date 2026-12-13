# Coming from Express

The routing and middleware shapes are familiar. The handler
signature and error handling are the two things to relearn.

## Basics

Express:

```js
app.get("/users/:id", (req, res) => {
  res.json({ id: req.params.id });
});
```

Kakuzu:

```rust
app.get("/users/:id", |c: Context| async move {
    let id: u32 = c.param("id")?;
    c.json(json!({ "id": id }))
});
```

One `Context` replaces `(req, res)`. There are no extractor types
to combine.

## Mapping

| Express | Kakuzu |
| --- | --- |
| `app.use(mw)` | `app.middleware(mw)` |
| `req.params.id` | `c.param("id")?` (400 on parse failure) |
| `req.query.page` | `c.query("page")?` |
| `req.body` (after `express.json()`) | `c.body_json().await?` (always available, size-limited) |
| `req.headers["x"]` | `c.header("x")` |
| `res.json(obj)` | `c.json(obj)` |
| `res.status(201).json(obj)` | `c.status(201).json(obj)` |
| `res.redirect(url)` | `c.redirect(url)?` |
| `res.send("hi")` | `c.text("hi")` |
| `next(err)` / `throw` | return `Err(...)` or use `?` |
| `express.Router()` | `Router::new()`, mount with `app.route("/api", r)` |
| `req.cookies` | `c.cookie("name")`, set with `Cookie::new(...)` |

## Errors

Express error middleware (`(err, req, res, next)`) becomes a
middleware that inspects the `Err` from `next.run(c).await`, or
just decode per handler: with `?` everywhere, most handlers need
no error code at all. Unhandled errors become
`{"error": "message"}` with the error's status; 5xx messages are
hidden from clients.

## Static files

`app.use(express.static("public"))` becomes
`app.middleware(static_files("public"))`, with path traversal
outside the root rejected and misses falling through to routes.
