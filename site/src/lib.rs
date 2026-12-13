//! The Kakuzu marketing site, built with Kakuzu itself.
//! Pages land one PR at a time (home first).

#![allow(non_snake_case)]

use kakuzu::prelude::*;

const SITE_CSS: &str = r#"
.kk-hero { text-align: center; padding: 4rem 0 2.5rem; }
.kk-hero h1 { font-size: clamp(2rem, 5vw, 3.4rem); line-height: 1.08; margin: 1rem 0; }
.kk-hero .kk-hero-sub { font-size: 1.2rem; color: var(--kk-muted); max-width: 44rem; margin: 0 auto 1.75rem; }
.kk-hero-actions { display: flex; gap: 0.75rem; justify-content: center; flex-wrap: wrap; }
.kk-section { padding: 2.5rem 0; }
.kk-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 1rem; }
.kk-footer { border-top: 1px solid var(--kk-border); padding: 2rem 0; color: var(--kk-muted); font-size: 0.9rem; }
.kk-codeblock { text-align: left; }
"#;

const HELLO_CODE: &str = r##"use kakuzu::prelude::*;

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = App::new();
    app.middleware(logger());
    app.middleware(cors());

    app.get("/", |c: Context| async move { c.text("Hello!") });

    app.get("/users/:id", |c: Context| async move {
        let id: u32 = c.param("id")?;
        c.json(json!({ "id": id }))
    });

    app.listen(3000).await
}"##;

fn site_nav(current: &str) -> Element {
    let links = [
        ("/", "Home"),
        ("/components", "Components"),
        ("/getting-started", "Get started"),
        ("/docs", "Docs"),
    ];
    let mut items: Vec<Element> = links
        .iter()
        .map(|(href, label)| {
            NavLink(NavLinkProps {
                href: href.to_string(),
                label: label.to_string(),
                current_path: if *href == current {
                    Some(current.to_string())
                } else {
                    None
                },
                ..Default::default()
            })
        })
        .collect();
    items.push(NavLink(NavLinkProps {
        href: "https://github.com/utachicodes/kakuzu".to_string(),
        label: "GitHub".to_string(),
        ..Default::default()
    }));
    Nav(NavProps {
        brand: Some("Kakuzu".to_string()),
        brand_href: Some("/".to_string()),
        children: Element::from_children(items),
    })
}

fn feature_card(title: &str, body: &str) -> Element {
    html! {
        <Card>
            <h3>{ title.to_string() }</h3>
            <p>{ body.to_string() }</p>
        </Card>
    }
}

pub fn home_page() -> Element {
    let features = vec![
        feature_card(
            "Familiar first",
            "Routes, middleware, and Context helpers mirror Hono and Express. app.middleware() replaces app.use() only because `use` is a Rust keyword.",
        ),
        feature_card(
            "Pages and components",
            "Rust components rendered on the server with html!. Layouts, metadata, forms, and API routes live in one project and one binary.",
        ),
        feature_card(
            "One Context object",
            "Params, query, headers, body, and shared state hang off a single Context. No extractor alphabet to learn before your first route.",
        ),
        feature_card(
            "Errors you can read",
            "Handlers return Result<Response, Error> and ? works everywhere. Ordinary mistakes produce short, specific compiler messages.",
        ),
        feature_card(
            "Zero JavaScript by default",
            "Pages are server-rendered HTML. Forms work with JS disabled. Browser code only ships for components that opt in later.",
        ),
        feature_card(
            "One static binary",
            "hyper and tokio under the hood, HTTP/1.1 and HTTP/2, graceful shutdown. Deploy a file, not a runtime.",
        ),
    ];

    html! {
        <Layout title="Kakuzu - Write Rust like you write Hono" description="A fullstack Rust web framework for developers coming from Hono, Express, or Next.js.">
            <Container>
                { site_nav("/") }

                <section class="kk-hero">
                    <Badge label="Fullstack Rust framework" />
                    <h1>{ "Write Rust like you write Hono." }</h1>
                    <p class="kk-hero-sub">{ "Ship pages and components like Next.js, as one Rust binary. A JavaScript developer reads a Kakuzu app and understands it in minutes." }</p>
                    <div class="kk-hero-actions">
                        <Button label="Get started" href="#getting-started" />
                        <Button label="View on GitHub" href="https://github.com/utachicodes/kakuzu" kind={ButtonKind::Secondary} />
                    </div>
                </section>

                <section class="kk-section">
                    <pre class="kk-codeblock">{ HELLO_CODE.to_string() }</pre>
                </section>

                <section class="kk-section" id="features">
                    <h2>{ "Built for the first five minutes" }</h2>
                    <div class="kk-grid">{ features }</div>
                </section>

                <section class="kk-section" id="getting-started">
                    <h2>{ "Get started from a clone" }</h2>
                    <p>{ "Kakuzu is not on crates.io yet. Clone the repo and run an example:" }</p>
                    <pre>{ "git clone https://github.com/utachicodes/kakuzu\ncd kakuzu\ncargo run --example hello\ncargo run --example fullstack" }</pre>
                    <p>{ "The hello example serves a JSON API. The fullstack example serves pages, components, a working form, and the same API from one binary." }</p>
                </section>

                <footer class="kk-footer">
                    <p>{ "Kakuzu is built with Kakuzu. This page is server-rendered Rust components, no JavaScript." }</p>
                </footer>
            </Container>
        </Layout>
    }
}

fn gallery_section(title: &str, demo: Element, source: &str) -> Element {
    html! {
        <section class="kk-section">
            <h2>{ title.to_string() }</h2>
            { demo }
            <pre>{ source.to_string() }</pre>
        </section>
    }
}

pub fn components_page() -> Element {
    let sections = vec![
        gallery_section(
            "Badge",
            html! {
                <p>
                    <Badge label="new" />
                    <Badge label="stable" variant="success" />
                    <Badge label="beta" variant="warning" />
                </p>
            },
            r#"<Badge label="new" />
<Badge label="stable" variant="success" />"#,
        ),
        gallery_section(
            "Button",
            html! {
                <p>
                    <Button label="Primary" />
                    <Button label="Secondary" kind={ButtonKind::Secondary} />
                    <Button label="Danger" kind={ButtonKind::Danger} />
                    <Button label="Docs" href="/components" kind={ButtonKind::Ghost} />
                </p>
            },
            r#"<Button label="Primary" />
<Button label="Danger" kind={ButtonKind::Danger} />"#,
        ),
        gallery_section(
            "Input and Textarea",
            html! {
                <div>
                    <Input name="email" label="Email" value="ada@example.com" error="Looks invalid" required=true />
                    <Textarea name="bio" label="Bio" value="Hello from Rust" rows={Some(3)} />
                </div>
            },
            r#"<Input name="email" label="Email" error="Looks invalid" required=true />"#,
        ),
        gallery_section(
            "Select, Checkbox, Radio",
            html! {
                <div>
                    <Select name="role" label="Role" options={vec![("admin".to_string(), "Admin".to_string()), ("user".to_string(), "User".to_string())]} selected="user" />
                    <Checkbox name="agree" label="I agree" checked=true />
                    <Radio name="plan" label="Pro" value="pro" checked=true />
                </div>
            },
            r#"<Select name="role" options={options} selected="user" />"#,
        ),
        gallery_section(
            "Card and Alert",
            html! {
                <div>
                    <Alert kind={AlertKind::Success} title="Done">{"Saved successfully."}</Alert>
                    <Card><p>{"Card content goes here."}</p></Card>
                </div>
            },
            r#"<Alert kind={AlertKind::Success} title="Done">Saved</Alert>"#,
        ),
        gallery_section(
            "Table",
            html! {
                <Table caption="People" headers={vec!["Name".to_string(), "Role".to_string()]} rows={vec![vec!["Ada".to_string(), "Engineer".to_string()]]} />
            },
            r#"<Table caption="People" headers={headers} rows={rows} />"#,
        ),
        gallery_section(
            "Counter island (live)",
            html! { <Counter initial={2} label="Count" /> },
            "Works with JavaScript disabled (buttons inert). This page includes the islands script, so here it responds to clicks.",
        ),
        gallery_section(
            "Dialog",
            html! {
                <Dialog id="demo-dialog">
                    <p>{"Native dialog content. Open it with showModal()."}</p>
                </Dialog>
            },
            "<Dialog id=\"demo-dialog\">...</Dialog> (native element, closed by default)",
        ),
    ];

    html! {
        <Layout title="Components - Kakuzu" description="Every built-in Kakuzu component, rendered live.">
            <Container>
                { site_nav("/components") }
                <h1>{ "Components" }</h1>
                <p>{ "The built-in UI components of Kakuzu, rendered live on this page with the source that produced them. All of them are server-rendered Rust functions on semantic HTML." }</p>
                { sections }
                <footer class="kk-footer">
                    <p>{ "Kakuzu is built with Kakuzu." }</p>
                </footer>
            </Container>
            <script src="/assets/kakuzu-islands.js" defer></script>
        </Layout>
    }
}

const FIRST_API: &str = r##"use kakuzu::prelude::*;

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = App::new();
    app.get("/users/:id", |c: Context| async move {
        let id: u32 = c.param("id")?;
        c.json(json!({ "id": id }))
    });
    app.listen(3000).await
}"##;

const FIRST_PAGE: &str = r##"app.get("/", |c: Context| async move {
    c.html(html! {
        <Layout title="Home">
            <Container>
                <h1>{ "Welcome" }</h1>
                <form method="post" action="/add">
                    <Input name="entry" label="Say something" />
                    <Button label="Add" submit=true />
                </form>
            </Container>
        </Layout>
    })
});"##;

pub fn getting_started_page() -> Element {
    html! {
        <Layout title="Getting started - Kakuzu" description="Clone Kakuzu, run the hello example, scaffold a project, and write your first route and page.">
            <Container>
                { site_nav("/getting-started") }
                <h1>{ "Getting started" }</h1>
                <p>{ "From clone to a running JSON API in about a minute. Kakuzu is not on crates.io yet, so the first steps run from a clone." }</p>

                <section class="kk-section">
                    <h2>{ "1. Run the hello example" }</h2>
                    <pre>{ "git clone https://github.com/utachicodes/kakuzu\ncd kakuzu\ncargo run --example hello" }</pre>
                    <p>{ "Then:" }</p>
                    <pre>{ "curl http://localhost:3000/users/42\ncurl -X POST -H 'Content-Type: application/json' -d '{\"name\":\"ada\"}' http://localhost:3000/users" }</pre>
                </section>

                <section class="kk-section">
                    <h2>{ "2. Scaffold your own project" }</h2>
                    <p>{ "The kakuzu CLI (from the same repo, until it is published standalone) scaffolds an API or a fullstack app:" }</p>
                    <pre>{ "cargo run -p kakuzu-cli -- new my-app --api\ncargo run -p kakuzu-cli -- new my-site\ncd my-app && cargo run" }</pre>
                    <p>{ "Dev loop and release build:" }</p>
                    <pre>{ "kakuzu dev    # rebuild and restart on change\nkakuzu build  # release binary into dist/" }</pre>
                </section>

                <section class="kk-section">
                    <h2>{ "3. Your first API route" }</h2>
                    <pre>{ FIRST_API.to_string() }</pre>
                    <p>{ "Handlers take one Context. Typed params and ? errors are built in: a non-numeric id is a 400 naming the param." }</p>
                </section>

                <section class="kk-section">
                    <h2>{ "4. Your first page" }</h2>
                    <pre>{ FIRST_PAGE.to_string() }</pre>
                    <p>{ "Pages are routes returning components. Forms post to routes and work without JavaScript. See the fullstack example for the complete loop." }</p>
                </section>

                <section class="kk-section">
                    <h2>{ "Next" }</h2>
                    <p>
                        <Button label="Browse components" href="/components" />
                        <span>{ " " }</span>
                        <Button label="Read the guides on GitHub" href="https://github.com/utachicodes/kakuzu/blob/main/docs/migrations/nextjs.md" kind={ButtonKind::Secondary} />
                    </p>
                </section>

                <footer class="kk-footer">
                    <p>{ "Kakuzu is built with Kakuzu." }</p>
                </footer>
            </Container>
        </Layout>
    }
}

pub fn docs_page() -> Element {
    let base = "https://github.com/utachicodes/kakuzu/blob/main";
    let guides: Vec<Element> = [
        (
            "Coming from Next.js",
            "Pages, components, layouts, forms, and API routes, mapped with honest gaps.",
            "docs/migrations/nextjs.md",
        ),
        (
            "Coming from Hono",
            "Your mental model carries over. The syntax changes are mechanical.",
            "docs/migrations/hono.md",
        ),
        (
            "Coming from Express",
            "One Context replaces (req, res). Errors become values you return.",
            "docs/migrations/express.md",
        ),
        (
            "Rust concepts you will meet",
            "async move closures, ?, Arc state, and ownership. Only what Kakuzu examples need.",
            "docs/rust-concepts.md",
        ),
        (
            "Benchmarks vs Axum",
            "Method, machine, and measured numbers with the caveats next to them.",
            "docs/benchmarks.md",
        ),
        (
            "Design doc",
            "The Phase 0 decisions: public API, handler storage, error model, and risks.",
            "docs/design.md",
        ),
        (
            "Changelog",
            "What landed in each phase, newest first.",
            "CHANGELOG.md",
        ),
        (
            "Release checklist",
            "Versioning policy and the steps before a first crates.io release.",
            "docs/release.md",
        ),
    ]
    .iter()
    .map(|(title, desc, path)| {
        html! {
            <Card>
                <h3>{ title.to_string() }</h3>
                <p>{ desc.to_string() }</p>
                <Button label="Read" href={format!("{base}/{path}")} />
            </Card>
        }
    })
    .collect();

    html! {
        <Layout title="Docs - Kakuzu" description="Migration guides, Rust concepts, benchmarks, and the design doc.">
            <Container>
                { site_nav("/docs") }
                <h1>{ "Documentation" }</h1>
                <p>{ "Guides live in the repo so they version with the code. There is no hosted API reference yet (no crates.io release), so build the rustdoc locally:" }</p>
                <pre>{ "cargo doc --open" }</pre>
                <div class="kk-grid">{ guides }</div>
                <footer class="kk-footer">
                    <p>{ "Kakuzu is built with Kakuzu." }</p>
                </footer>
            </Container>
        </Layout>
    }
}

/// The marketing site app. One route per page as pages land.
pub fn app() -> App {
    let mut app = App::new();
    app.middleware(logger());

    // Default stylesheet plus site-specific rules, one file.
    app.get("/assets/kakuzu.css", |c: Context| async move {
        let css = format!("{}\n{}", default_stylesheet(), SITE_CSS);
        c.bytes(css, "text/css; charset=utf-8")
    });

    app.get("/assets/kakuzu-islands.js", |c: Context| async move {
        c.bytes(islands_script(), "text/javascript; charset=utf-8")
    });

    app.get("/", |c: Context| async move { c.html(home_page()) });
    app.get("/components", |c: Context| async move {
        c.html(components_page())
    });
    app.get("/getting-started", |c: Context| async move {
        c.html(getting_started_page())
    });
    app.get("/docs", |c: Context| async move { c.html(docs_page()) });

    app
}
