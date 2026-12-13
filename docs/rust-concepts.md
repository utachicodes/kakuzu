# Rust concepts you will actually meet

Only the Rust a Kakuzu user needs. Everything below appears in the
examples.

## `async move` closures

Handlers are closures with an async block that owns the context:

```rust
app.get("/users/:id", |c: Context| async move {
    c.text("hi")
});
```

- `|c: Context|` says the closure takes the one context object.
- `async move` means the future owns `c` (and anything captured).
  Without `move`, captured values stay borrowed and the handler
  cannot be stored in the router.
- To capture a value from `main`, clone an `Arc` into the closure:
  `move |c| async move { ... }` with the `Arc` cloned first.

## `?` and `Result`

Handlers return `Result<Response, Error>`. The `?` operator returns
early on `Err` and unwraps `Ok`:

```rust
app.post("/users", |c: Context| async move {
    let user: NewUser = c.body_json().await?; // 400 on bad JSON
    let id: u32 = c.param("id")?;             // 400 on bad param
    c.status(201).json(user)
});
```

Any error that converts into `kakuzu::Error` works with `?`.
Context builders also return `Result`, which is why the last
expression can be `c.json(...)` directly.

## Shared state with `Arc`

Set state once, read it anywhere:

```rust
struct Counter(Arc<std::sync::atomic::AtomicUsize>);

let mut app = App::new().with_state(Counter(Arc::new(AtomicUsize::new(0))));
// in a handler:
let state = c.state::<Counter>()?;
let n = state.0.fetch_add(1, Ordering::SeqCst);
```

`Arc<T>` is a reference-counted shared pointer: cloning it is cheap
and gives another owner. `c.state::<T>()?` returns `Arc<T>` so the
value can outlive the request context, which middleware needs when
it passes the context to `next.run(c)`.

## Ownership by value

`Context` is passed by value into handlers and middleware. Moving
it into `next.run(c)` hands ownership down the chain. That is the
Rust norm here, not a borrow puzzle: handlers consume the request.

## Components are functions

A component is a plain function from a props struct to an `Element`:

```rust
fn Badge(props: BadgeProps) -> Element {
    html! { <span class="kk-badge">{ props.label }</span> }
}
```

No trait to implement, no lifecycle hooks. Call it from `html!` as
`<Badge label="new" />` and the macro builds the props struct.
