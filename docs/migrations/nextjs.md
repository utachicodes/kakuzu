# Coming from Next.js

Kakuzu covers the Next.js shape (pages, components, layouts, forms,
API routes, one deployable) with Rust components instead of TSX.
Differences are stated plainly below, including the gaps.

## Route to page

Next.js (file routing):

```tsx
// app/page.tsx
export default function Page() {
  return <h1>Welcome</h1>;
}
```

Kakuzu (explicit route):

```rust
app.get("/", |c: Context| async move {
    c.html(html! { <h1>{ "Welcome" }</h1> })
});
```

One `main.rs` lists every route. File-based routing exists in
Next.js because the framework scans your folder; Kakuzu registers
routes in code so the whole app is readable in one place.
Generating that registration from a pages directory is an open
design question (see `docs/design.md`), not shipped.

## Component to component

Next.js:

```tsx
function Badge({ label }: { label: string }) {
  return <span className="badge">{label}</span>;
}
<Badge label="new" />
```

Kakuzu:

```rust
fn Badge(props: BadgeProps) -> Element {
    html! { <span class="kk-badge">{ props.label }</span> }
}
html! { <Badge label="new" /> }
```

- `className` is `class`.
- Props are a Rust struct (`BadgeProps`), filled by the macro.
- Text is escaped by default. `Element::raw(...)` is the explicit
  unescaped escape hatch (the equivalent of `dangerouslySetInnerHTML`).

## Layout and metadata

Next.js `app/layout.tsx` plus `metadata` exports map to the
`Layout` component:

```rust
html! {
    <Layout title="Home" description="Welcome">
        <h1>{ "Welcome" }</h1>
    </Layout>
}
```

Nested layouts compose by wrapping components. There are no
`generateMetadata` functions; title and description are props.

## Data loading

There is no `getServerSideProps`. The async page handler awaits
the database or shared state, then passes plain data to sync
components:

```rust
app.get("/users/:id", |c: Context| async move {
    let id: u32 = c.param("id")?;
    let state = c.state::<AppState>()?;
    let name = state.find_name(id).await;
    c.html(html! { <p>{ name }</p> })
});
```

## Forms and server actions

A form posts to a Kakuzu route. Read it with `c.form_str(name)?`,
validate, then redirect on success (Post/Redirect/Get) or
re-render with errors next to the fields, values preserved. This
needs no JavaScript.

## Interactivity

Next.js hydrates components by default. Kakuzu pages ship no
JavaScript. Interactive pieces opt in as islands (Phase 5: the
`Counter` component plus the 674-byte islands runtime). Rich
client state (signals, stores) is not there yet; see
`docs/islands-spike.md` for the measured decision and limits.

## API routes and middleware

`app/api/.../route.ts` becomes a normal route returning
`c.json(...)`. Next.js middleware becomes
`app.middleware(|c, next| async move { ... })` (onion model).
