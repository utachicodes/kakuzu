//! The Kakuzu marketing site, built with Kakuzu itself.

#![allow(non_snake_case)]

use kakuzu::prelude::*;

const SITE_CSS: &str = r##"
:root {
  --bg: #fbfaf7;
  --bg-elev: #ffffff;
  --bg-soft: #f3f1ec;
  --text: #1b1d1f;
  --muted: #5d6670;
  --line: #e4e1da;
  --line-strong: #cfcac0;
  --accent: #d4552a;
  --accent-2: #b8471f;
  --accent-soft: rgba(212, 85, 42, 0.08);
  --good: #1f8f4a;
  --radius: 10px;
  --shadow: 0 8px 30px rgba(27,29,31,.06);
  --kk-bg: var(--bg);
  --kk-fg: var(--text);
  --kk-muted: var(--muted);
  --kk-border: var(--line);
  --kk-surface: var(--bg-elev);
  --kk-accent: var(--accent);
  --kk-accent-fg: #fff;
  --kk-maxw: 1120px;
}
* { box-sizing: border-box; }
html { scroll-behavior: smooth; color-scheme: light; background: #fbfaf7; }
body { overflow-x: hidden;
  margin: 0;
  background: var(--bg);
  color: var(--text);
  font-family: Inter, ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
  line-height: 1.5;
  -webkit-font-smoothing: antialiased;
  text-rendering: optimizeLegibility;
}
a { color: inherit; }
img { max-width: 100%; display: block; }
pre, code { font-family: "JetBrains Mono", ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace; }
pre {
  background: #f5f3ef;
  border: 1px solid var(--line);
  border-radius: 10px;
  padding: 1.1rem 1.2rem;
  overflow: auto;
  color: #2a2f35;
  font-size: 0.88rem;
  line-height: 1.7;
  margin: 0;
}
code { font-size: 0.92em; }
p { color: var(--muted); }
h1, h2, h3, h4 { letter-spacing: -0.02em; margin: 0; color: var(--text); }
h1 { font-size: clamp(2.4rem, 6vw, 4.5rem); line-height: 1.02; font-weight: 700; }
h2 { font-size: clamp(1.7rem, 3.5vw, 2.6rem); line-height: 1.1; font-weight: 650; }
h3 { font-size: 1.05rem; line-height: 1.3; font-weight: 600; }

/* layout */
.kk-container, .container { width: min(var(--kk-maxw), calc(100% - 48px)); margin: 0 auto; }
.site-shell { min-height: 100vh; }

/* nav */
nav.nav, .kk-nav {
  position: sticky;
  top: 0;
  z-index: 50;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
  padding: 1rem 0;
  margin: 0 0 1rem;
  background: #fbfaf7;
  border-bottom: 1px solid var(--line);
}
.nav-brand {
  font-size: 1.1rem;
  font-weight: 700;
  text-decoration: none;
  letter-spacing: -0.03em;
  display: inline-flex;
  align-items: center;
  gap: .55rem;
  color: var(--text);
}
.nav-brand::before {
  content: "";
  width: 10px; height: 10px; border-radius: 3px;
  background: linear-gradient(135deg, var(--accent), var(--accent-2));
  box-shadow: 0 0 0 4px rgba(212,85,42,.10);
  display: inline-block;
}
.nav-links { display: flex; align-items: center; gap: 1.25rem; flex-wrap: wrap; }
.nav-links a {
  color: var(--muted);
  text-decoration: none;
  font-size: 0.92rem;
  transition: color .15s ease;
}
.nav-links a:hover, .nav-links a[aria-current="page"] { color: var(--text); }

/* hero */
.hero, .kk-hero {
  padding: 4.5rem 0 1.5rem;
  display: grid;
  grid-template-columns: 1fr;
  gap: 2rem;
  justify-items: center;
  text-align: center;
  position: relative;
  max-width: 980px;
  margin: 0 auto;
}
.hero::before {
  content: "";
  position: absolute;
  top: -20px; left: 50%;
  transform: translateX(-50%);
  width: 520px; height: 280px;
  background: radial-gradient(ellipse at center, rgba(212,85,42,.10), rgba(212,85,42,0) 72%);
  pointer-events: none;
  filter: blur(10px);
}
.eyebrow {
  display: inline-flex;
  align-items: center;
  gap: .5rem;
  font-size: .8rem;
  font-weight: 600;
  letter-spacing: .08em;
  text-transform: uppercase;
  color: var(--accent);
  margin-bottom: 1.25rem;
}
.eyebrow::before {
  content: "";
  width: 28px; height: 1px; background: var(--accent);
  display: inline-block;
}
.hero h1 { margin-bottom: 1.25rem; max-width: 760px; }
.hero h1 .accent { color: var(--accent); }
.accent-shimmer {
  background: linear-gradient(90deg, var(--accent), #ff8a5c, var(--accent));
  background-size: 200% auto;
  -webkit-background-clip: text;
  background-clip: text;
  color: transparent;
  animation: shimmer 3.2s linear infinite;
}
@keyframes shimmer { 0% { background-position: 0% center; } 100% { background-position: 200% center; } }
.hero-line { animation: rise .7s ease both; }
@keyframes rise { from { opacity: 0; transform: translateY(10px); } to { opacity: 1; transform: translateY(0); } }
.hero-sub {
  font-size: 1.15rem;
  line-height: 1.75;
  color: #4f5963;
  max-width: 700px;
  margin: 0 auto 2rem;
}
.hero-actions { display: flex; gap: .85rem; align-items: center; justify-content: center; flex-wrap: wrap; margin-bottom: 1.5rem; }
.hero-meta {
  display: flex; gap: 1.25rem; flex-wrap: wrap; justify-content: center;
  color: var(--muted); font-size: .86rem;
}
.hero-meta span { display: inline-flex; align-items: center; gap: .45rem; }
.hero-meta span::before { content: "✓"; color: var(--good); font-size: .8rem; }
.hero-code {
  background: #fff;
  border: 1px solid var(--line);
  border-radius: 16px;
  box-shadow: var(--shadow);
  overflow: hidden;
  min-width: 0;
  width: min(860px, 100%);
  text-align: left;
}
.code-head {
  display: flex; align-items: center; gap: .45rem;
  padding: .85rem 1rem;
  border-bottom: 1px solid var(--line);
  background: #fbfaf8;
}
.dot { width: 10px; height: 10px; border-radius: 50%; background: #d8d3cb; display: inline-block; }
.dot.r { background: #ff5f57; } .dot.y { background: #febc2e; } .dot.g { background: #28c840; }
.code-file { margin-left: .75rem; color: #6b7680; font-size: .78rem; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; }
.hero-code pre { border: 0; border-radius: 0; background: transparent; padding: 1.25rem; font-size: .84rem; line-height: 1.75; color: #2a2f35; }

/* sections */
.section { padding: 4.5rem 0; }
.section-head { margin-bottom: 2rem; max-width: 720px; margin-left: auto; margin-right: auto; text-align: center; }
.section-head p { margin: .9rem auto 0; font-size: 1.05rem; line-height: 1.75; }
.section-label {
  font-size: .78rem; font-weight: 700; letter-spacing: .1em; text-transform: uppercase;
  color: var(--accent); margin-bottom: .9rem; display: block;
}

/* grids/cards */
.grid-3 { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 1rem; }
.grid-2 { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 1rem; }
.card, .kk-card {
  background: var(--bg-elev);
  border: 1px solid var(--line);
  border-radius: var(--radius);
  padding: 1.4rem;
  min-width: 0;
}
.card h3 { margin-bottom: .55rem; font-size: 1rem; }
.card p { margin: 0; font-size: .94rem; line-height: 1.7; color: #5a646f; }
.card .icon {
  width: 36px; height: 36px; border-radius: 10px;
  display: flex; align-items: center; justify-content: center;
  background: var(--accent-soft); color: var(--accent);
  font-size: .95rem; margin-bottom: 1rem; font-weight: 700;
}

/* code/install block */
.split {
  display: grid; grid-template-columns: minmax(0,.9fr) minmax(0,1.1fr); gap: 2rem; align-items: start;
  text-align: left;
}
.cmd-block {
  background: #fff; border: 1px solid var(--line); border-radius: 10px; overflow: hidden; text-align: left;
}
.cmd-row {
  padding: .9rem 1rem; border-bottom: 1px solid var(--line);
  font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: .86rem; color: #2a2f35;
  display: flex; gap: .75rem;
}
.cmd-row:last-child { border-bottom: 0; }
.prompt { color: var(--accent); user-select: none; }
.muted-line { color: #6f7a85; }

/* buttons */
.btn, button.btn, a.btn, .kk-button, button.kk-button, a.kk-button {
  display: inline-flex; align-items: center; justify-content: center; gap: .5rem;
  padding: .78rem 1.2rem;
  border-radius: 10px;
  border: 1px solid transparent;
  font-size: .92rem;
  font-weight: 600;
  text-decoration: none;
  cursor: pointer;
  transition: transform .12s ease, background .15s ease, border-color .15s ease, color .15s ease;
  font-family: inherit;
}
.btn:hover, .kk-button:hover { transform: translateY(-1px); }
.btn-primary, .kk-button-primary, .kk-button {
  background: var(--accent); color: #16110e; border-color: var(--accent);
}
.btn-primary:hover, .kk-button-primary:hover, .kk-button:hover { background: #c24d26; border-color: #c24d26; }
.btn-secondary, .kk-button-secondary {
  background: transparent; color: var(--text); border-color: #cfcac0;
}
.btn-secondary:hover, .kk-button-secondary:hover { border-color: #9a9488; background: #f6f4f0; }
.btn-ghost, .kk-button-ghost { background: transparent; color: var(--muted); border-color: transparent; padding-left: .2rem; padding-right: .2rem; }
.btn-ghost:hover, .kk-button-ghost:hover { color: var(--text); }
:focus-visible { outline: 2px solid var(--accent); outline-offset: 3px; }
.btn:focus-visible, .kk-button:focus-visible, a:focus-visible, input:focus-visible, select:focus-visible, textarea:focus-visible { outline: 2px solid var(--accent); outline-offset: 3px; }

/* badges */
.badge, .kk-badge {
  display: inline-flex; align-items: center;
  padding: .28rem .65rem; border-radius: 999px;
  font-size: .74rem; font-weight: 600;
  background: #f3f1ec; color: #4f5963; border: 1px solid #ddd8d0;
}

/* page header (docs/getting started) */
.page-head { padding: 3.5rem 0 1.5rem; max-width: 760px; margin-left: auto; margin-right: auto; text-align: center; }
.page-head p { font-size: 1.1rem; line-height: 1.8; margin: 1rem auto 0; }
.prose-section { padding: 1.5rem 0 2rem; border-top: 1px solid var(--line); }
.prose-section h2 { font-size: 1.35rem; margin-bottom: .75rem; }
.prose-section p { margin: .75rem 0 1rem; line-height: 1.75; max-width: 760px; }
.prose-section pre { margin-top: .75rem; }

/* docs grid */
.docs-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 1rem; padding: 1rem 0 2rem; }
.doc-card {
  background: var(--bg-elev); border: 1px solid var(--line); border-radius: var(--radius);
  padding: 1.35rem; display: flex; flex-direction: column; gap: .65rem;
}
.doc-card p { margin: 0; line-height: 1.7; font-size: .93rem; flex: 1; }
.doc-card .doc-link {
  color: var(--accent); text-decoration: none; font-size: .9rem; font-weight: 600;
}
.doc-card .doc-link:hover { text-decoration: underline; }

/* footer */
.footer, .kk-footer {
  border-top: 1px solid var(--line);
  padding: 2rem 0 3rem;
  margin-top: 2rem;
  color: #67727d;
  font-size: .88rem;
  display: flex; justify-content: space-between; gap: 1rem; flex-wrap: wrap;
}
.footer a { color: #4f5963; text-decoration: none; }
.footer a:hover { color: var(--text); }
.footer-links { display: flex; gap: 1.25rem; flex-wrap: wrap; }

/* component gallery */
.gallery-section { padding: 2rem 0; border-top: 1px solid var(--line); }
.gallery-section h2 { font-size: 1.2rem; margin-bottom: 1rem; }
.gallery-demo { padding: 1.25rem; background: var(--bg-elev); border: 1px solid var(--line); border-radius: 12px 12px 0 0; }
.gallery-section pre { border-radius: 0 0 12px 12px; border-top: 0; }

/* notices / status */
.notice {
  background: #fff;
  border: 1px solid var(--line);
  border-left: 4px solid var(--accent);
  border-radius: 8px;
  padding: 1rem 1.1rem;
  color: #4f5963;
  font-size: .94rem;
  line-height: 1.7;
  max-width: 860px;
  margin: 0 auto;
  text-align: left;
}
.notice strong { color: var(--text); }
.notice + .notice { margin-top: .85rem; }
.notice-muted { border-left-color: #b8b2a8; }
.notice p { margin: 0; color: inherit; }
.status-row { display: flex; gap: .6rem; flex-wrap: wrap; justify-content: center; margin-top: 1.25rem; }

/* benchmark table */
.bench-table {
  width: min(860px, 100%);
  margin: 0 auto;
  border: 1px solid var(--line);
  border-radius: 10px;
  overflow: hidden;
  background: #fff;
  text-align: left;
}
.bench-table table { margin: 0; }
.bench-table th { background: #fbfaf8; font-size: .8rem; letter-spacing: .02em; color: #4f5963; }
.bench-table td { font-size: .92rem; color: #4f5963; vertical-align: top; }
.bench-table td strong { color: var(--text); font-weight: 600; }
.bench-table td.num { font-family: "JetBrains Mono", ui-monospace, SFMono-Regular, Menlo, monospace; color: var(--text); white-space: nowrap; }
.caveats { max-width: 860px; margin: 1rem auto 0; font-size: .84rem; color: #6a737d; line-height: 1.75; text-align: left; }
.caveats ul { margin: .4rem 0 0; padding-left: 1.1rem; }
.caveats li { margin: .25rem 0; }

/* forms/inputs in gallery */
input, select, textarea {
  background: #fff; color: var(--text); border: 1px solid #cfcac0;
  border-radius: 8px; padding: .65rem .8rem; font: inherit;
}
label { color: #2f363d; font-size: .92rem; }
table { width: 100%; border-collapse: collapse; }
th, td { padding: .75rem .8rem; border-bottom: 1px solid var(--line); text-align: left; }
th { color: #2f363d; font-size: .85rem; }
.dialog, dialog { background: var(--bg-elev); color: var(--text); border: 1px solid var(--line); border-radius: 12px; padding: 1.25rem; }

@media (max-width: 980px) {
  .hero { grid-template-columns: 1fr; padding-top: 3.5rem; }
  .grid-3 { grid-template-columns: 1fr 1fr; }
  .split { grid-template-columns: 1fr; }
  .docs-grid { grid-template-columns: 1fr; }
}
/* animations */
@keyframes fadeUp { from { opacity: 0; transform: translateY(14px); } to { opacity: 1; transform: translateY(0); } }
@keyframes growBar { from { width: 0; } }
.fade-up { opacity: 0; animation: fadeUp .55s ease forwards; }
.delay-1 { animation-delay: .08s; } .delay-2 { animation-delay: .16s; } .delay-3 { animation-delay: .24s; } .delay-4 { animation-delay: .32s; }
@media (prefers-reduced-motion: reduce) {
  .fade-up { opacity: 1; animation: none; transform: none; }
  .bar-fill { animation: none !important; }
}

/* speed chart */
.chart { width: min(860px, 100%); margin: 0 auto; text-align: left; }
.chart-row { margin-bottom: 1rem; }
.chart-label { display: flex; justify-content: space-between; gap: 1rem; font-size: .88rem; margin-bottom: .35rem; color: #3e4650; }
.chart-label strong { color: var(--text); font-weight: 600; }
.chart-track { height: 12px; background: #eceae5; border-radius: 999px; overflow: hidden; position: relative; }
.bar-fill { height: 100%; border-radius: 999px; background: #c9c4bc; width: 0; animation: growBar .9s ease forwards; }
.bar-fill.kakuzu { background: var(--accent); }
.chart-note { margin-top: 1rem; font-size: .84rem; color: #6a737d; text-align: center; line-height: 1.7; }
.chart-legend { display: flex; gap: 1rem; justify-content: center; flex-wrap: wrap; margin: .75rem 0 0; font-size: .82rem; color: #5d6670; }
.legend-dot { width: 10px; height: 10px; border-radius: 3px; display: inline-block; margin-right: .35rem; vertical-align: middle; }

/* agent section */
.agent-grid { display: grid; grid-template-columns: repeat(2, minmax(0,1fr)); gap: 1rem; text-align: left; }
.agent-item { background: var(--bg-elev); border: 1px solid var(--line); border-radius: var(--radius); padding: 1.25rem; }
.agent-item h3 { font-size: 1rem; margin-bottom: .45rem; }
.agent-item p { margin: 0; font-size: .93rem; line-height: 1.7; color: #5a646f; }
.agent-item code { background: #f3f1ec; padding: .1rem .35rem; border-radius: 5px; font-size: .84em; }

@media (max-width: 640px) {
  .kk-container, .container { width: min(var(--kk-maxw), calc(100% - 32px)); }
  .grid-3, .grid-2, .agent-grid { grid-template-columns: 1fr; }
  .nav-links { gap: .85rem; }
  .hero { padding-top: 2.5rem; }
  h1 { font-size: 2.4rem; }
}
"##;

const HELLO_CODE: &str = r##"use kakuzu::prelude::*;

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = App::new();

    app.get("/", |c: Context| async move {
        c.html(html! {
            <Layout title="Home">
                <h1>{ "Hello from Kakuzu" }</h1>
                <p>{ "Server-rendered. No JS by default." }</p>
                <Counter initial=0 />
            </Layout>
        })
    });

    app.listen(3000).await
}"##;

fn site_nav(current: &str) -> Element {
    let links = [
        ("/", "Home"),
        ("/getting-started", "Get started"),
        ("/components", "Components"),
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

fn feature_card(icon: &str, title: &str, body: &str) -> Element {
    html! {
        <div class="card">
            <div class="icon">{ icon.to_string() }</div>
            <h3>{ title.to_string() }</h3>
            <p>{ body.to_string() }</p>
        </div>
    }
}

pub fn home_page() -> Element {
    let features = vec![
        feature_card(
            "◻",
            "No JS by default",
            "Pages render as HTML on the server. Plain pages ship 0 bytes of JavaScript. Forms work without a client runtime.",
        ),
        feature_card(
            "◈",
            "Islands when needed",
            "Add interactivity only where it matters. A counter island loads 674 bytes of runtime, and only on pages that use it.",
        ),
        feature_card(
            "→",
            "Familiar routing",
            "Routes, middleware, and a single Context. Handlers return Result<Response, Error>, so failures are explicit.",
        ),
        feature_card(
            "⌁",
            "Server-rendered pages",
            "Build pages and components with html!. Layouts, forms, and API routes live in one project.",
        ),
        feature_card(
            "⚡",
            "Fast, small core",
            "Powered by hyper and tokio. A small, predictable Rust core with no GC pauses and no event-loop tuning.",
        ),
        feature_card(
            "▣",
            "One binary deploy",
            "Build it, copy it, run it. Server, routes, and pages ship as one artifact.",
        ),
    ];

    html! {
        <Layout title="Kakuzu - Fullstack web framework in Rust" description="Kakuzu is an alpha fullstack web framework for Rust. Server-rendered pages, islands for interactivity, no JavaScript by default, and one deployable binary.">
            <div class="site-shell">
            <Container>
                { site_nav("/") }

                <main id="main-content">
                <section class="hero kk-hero" aria-labelledby="hero-title">
                    <div class="hero-copy">
                        <div class="eyebrow fade-up">{ "Alpha · Fullstack Rust web framework" }</div>
                        <h1 id="hero-title" class="fade-up delay-1 hero-line">{ "The web, " }<span class="accent">{ "without the JavaScript tax" }</span>{ "." }</h1>
                        <p class="hero-sub fade-up delay-2">{ "Kakuzu is a small fullstack framework for building fast apps with server-rendered pages, interactive islands, and a single deployable binary. Plain pages ship no JavaScript by default." }</p>
                        <div class="hero-actions fade-up delay-3">
                            <a class="btn btn-primary" href="/getting-started">{ "Get started" }</a>
                            <a class="btn btn-secondary" href="https://github.com/utachicodes/kakuzu">{ "View on GitHub" }</a>
                        </div>
                        <div class="hero-meta fade-up delay-4">
                            <span>{ "0 B JS on plain pages" }</span>
                            <span>{ "Islands when needed" }</span>
                            <span>{ "One binary" }</span>
                        </div>
                        <p class="fade-up delay-4" style="margin-top:1.25rem;font-size:.88rem;color:#6a737d;">{ "This site is built with Kakuzu and server-rendered by Rust." }</p>
                    </div>
                    <div class="hero-code fade-up delay-2">
                        <div class="code-head">
                            <span class="dot r"></span><span class="dot y"></span><span class="dot g"></span>
                            <span class="code-file">{ "main.rs" }</span>
                        </div>
                        <pre>{ HELLO_CODE.to_string() }</pre>
                    </div>
                </section>

                <section class="section" aria-labelledby="status-title">
                    <div class="section-head">
                        <span class="section-label">{ "Status" }</span>
                        <h2 id="status-title">{ "Alpha, in the open." }</h2>
                        <p>{ "Kakuzu is usable for experiments and early projects. APIs and tooling may change before 1.0." }</p>
                    </div>
                    <div class="notice" role="note">
                        <p><strong>{ "Alpha notice: " }</strong>{ "Kakuzu is in active development. Expect breaking changes and rough edges. Do not use it for security-critical production workloads yet." }</p>
                    </div>
                    <div class="notice notice-muted" style="margin-top:.85rem;">
                        <p><strong>{ "Security note: " }</strong>{ "Security hardening is in progress. Post-quantum transport is a design goal and should be treated as experimental, not audited, and not a security guarantee until implemented and reviewed." }</p>
                    </div>
                </section>

                <section class="section" aria-labelledby="why-title">
                    <div class="section-head">
                        <span class="section-label">{ "Why Kakuzu" }</span>
                        <h2 id="why-title">{ "A small framework with a clear default." }</h2>
                        <p>{ "Start with server-rendered HTML. Add islands only for the parts that need interactivity. Keep the whole app in one Rust project and deploy one binary." }</p>
                    </div>
                    <div class="grid-3">{ features }</div>
                </section>

                <section class="section" aria-labelledby="bench-title">
                    <div class="section-head">
                        <span class="section-label">{ "Measured numbers" }</span>
                        <h2 id="bench-title">{ "Small outputs, fast local microbench." }</h2>
                        <p>{ "These numbers are meant to be concrete, not promotional. Reproduce them on your own hardware before making decisions." }</p>
                    </div>
                    <div class="bench-table">
                        <table>
                            <thead>
                                <tr>
                                    <th>{ "Measure" }</th>
                                    <th>{ "Result" }</th>
                                    <th>{ "Notes" }</th>
                                </tr>
                            </thead>
                            <tbody>
                                <tr>
                                    <td><strong>{ "Plain page JavaScript" }</strong></td>
                                    <td class="num">{ "0 B" }</td>
                                    <td>{ "No client runtime on pages without islands." }</td>
                                </tr>
                                <tr>
                                    <td><strong>{ "Counter island runtime" }</strong></td>
                                    <td class="num">{ "674 B" }</td>
                                    <td>{ "Loaded only when an island is used." }</td>
                                </tr>
                                <tr>
                                    <td><strong>{ "JSON route throughput" }</strong></td>
                                    <td class="num">{ "~22,532 req/s" }</td>
                                    <td>{ "Local keep-alive microbench, single connection." }</td>
                                </tr>
                                <tr>
                                    <td><strong>{ "Deploy artifact" }</strong></td>
                                    <td class="num">{ "1 binary" }</td>
                                    <td>{ "Server, routes, and pages ship together." }</td>
                                </tr>
                            </tbody>
                        </table>
                    </div>
                    <div class="caveats">
                        <p><strong>{ "Caveats" }</strong></p>
                        <ul>
                            <li>{ "The throughput figure is a local microbenchmark (Apple M3 Pro, 2026-12-13), not a production SLA." }</li>
                            <li>{ "It uses a single keep-alive connection on loopback; it does not claim concurrency, TLS, or connection-churn performance." }</li>
                            <li>{ "Run your own benchmarks for your workload and hardware. Method details live in " }<a href="https://github.com/utachicodes/kakuzu/blob/main/docs/benchmarks.md">{ "docs/benchmarks.md" }</a>{ "." }</li>
                        </ul>
                    </div>
                </section>

                <section class="section" aria-labelledby="start-title">
                    <div class="section-head">
                        <span class="section-label">{ "Quick start" }</span>
                        <h2 id="start-title">{ "Run it locally in a minute." }</h2>
                        <p>{ "Kakuzu is not on crates.io yet. Clone the repo, run an example, and start from real code." }</p>
                    </div>
                    <div class="split" style="max-width:980px;margin:0 auto;">
                        <div style="text-align:left;">
                            <p>{ "Start with the hello example, then try the fullstack example to see pages, forms, and islands together." }</p>
                            <div style="margin-top:1.25rem;display:flex;gap:.75rem;flex-wrap:wrap;">
                                <a class="btn btn-primary" href="/getting-started">{ "Read the guide" }</a>
                                <a class="btn btn-secondary" href="/docs">{ "Browse docs" }</a>
                            </div>
                        </div>
                        <div class="cmd-block">
                            <div class="cmd-row"><span class="prompt">{ "$" }</span><span>{ "git clone https://github.com/utachicodes/kakuzu" }</span></div>
                            <div class="cmd-row"><span class="prompt">{ "$" }</span><span>{ "cd kakuzu" }</span></div>
                            <div class="cmd-row"><span class="prompt">{ "$" }</span><span>{ "cargo run --example hello" }</span></div>
                            <div class="cmd-row"><span class="muted-line">{ "# server running on http://localhost:3000" }</span></div>
                            <div class="cmd-row"><span class="prompt">{ "$" }</span><span>{ "cargo run --example fullstack" }</span></div>
                        </div>
                    </div>
                </section>

                <section class="section" style="padding-top:2rem;" aria-labelledby="proof-title">
                    <div class="section-head" style="max-width:760px;">
                        <span class="section-label">{ "Proof" }</span>
                        <h2 id="proof-title">{ "This website is built with Kakuzu." }</h2>
                        <p>{ "The page you're reading is server-rendered Rust served by Kakuzu. The component gallery loads the small island runtime only because it includes a live island." }</p>
                    </div>
                </section>
                </main>

                <footer class="footer">
                    <div>{ "Kakuzu — a small fullstack web framework for Rust." }</div>
                    <div class="footer-links">
                        <a href="/getting-started">{ "Get started" }</a>
                        <a href="/docs">{ "Docs" }</a>
                        <a href="/components">{ "Components" }</a>
                        <a href="https://github.com/utachicodes/kakuzu">{ "GitHub" }</a>
                    </div>
                </footer>
            </Container>
            </div>
        </Layout>
    }
}

pub fn components_page() -> Element {
    let sections = vec![
        gallery_section(
            "Badge",
            html! {
                <p>
                    <Badge label="new" />
                    <span>{ " " }</span>
                    <Badge label="stable" variant="success" />
                    <span>{ " " }</span>
                    <Badge label="beta" variant="warning" />
                </p>
            },
            r#"<Badge label="new" />
<Badge label="stable" variant="success" />
<Badge label="beta" variant="warning" />"#,
        ),
        gallery_section(
            "Button",
            html! {
                <p>
                    <Button label="Primary" />
                    <span>{ " " }</span>
                    <Button label="Secondary" kind={ButtonKind::Secondary} />
                    <span>{ " " }</span>
                    <Button label="Danger" kind={ButtonKind::Danger} />
                    <span>{ " " }</span>
                    <Button label="Docs" href="/components" kind={ButtonKind::Ghost} />
                </p>
            },
            r#"<Button label="Primary" />
<Button label="Secondary" kind={ButtonKind::Secondary} />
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
            r#"<Input name="email" label="Email" error="Looks invalid" required=true />
<Textarea name="bio" label="Bio" value="Hello from Rust" rows={Some(3)} />"#,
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
            r#"<Select name="role" options={options} selected="user" />
<Checkbox name="agree" label="I agree" checked=true />
<Radio name="plan" label="Pro" value="pro" checked=true />"#,
        ),
        gallery_section(
            "Card and Alert",
            html! {
                <div>
                    <Alert kind={AlertKind::Success} title="Done">{"Saved successfully."}</Alert>
                    <div style="height:.75rem"></div>
                    <Card><p>{"Card content goes here."}</p></Card>
                </div>
            },
            r#"<Alert kind={AlertKind::Success} title="Done">Saved</Alert>
<Card><p>Card content goes here.</p></Card>"#,
        ),
        gallery_section(
            "Table",
            html! {
                <Table caption="People" headers={vec!["Name".to_string(), "Role".to_string()]} rows={vec![vec!["Ada".to_string(), "Engineer".to_string()], vec!["Grace".to_string(), "Researcher".to_string()]]} />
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
                <Dialog id="demo-dialog" label="Demo dialog">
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
                <main id="main-content">
                <div class="page-head">
                    <span class="section-label">{ "Components" }</span>
                    <h1>{ "Built-in components, rendered live." }</h1>
                    <p>{ "These are Kakuzu's built-in UI components, rendered on the server with Rust. Each one is shown with the source that produced it." }</p>
                </div>
                { sections }
                </main>
                <footer class="footer">
                    <div>{ "Kakuzu — a small fullstack web framework for Rust." }</div>
                    <div class="footer-links">
                        <a href="/getting-started">{ "Get started" }</a>
                        <a href="/docs">{ "Docs" }</a>
                        <a href="https://github.com/utachicodes/kakuzu">{ "GitHub" }</a>
                    </div>
                </footer>
            </Container>
            <script src="/assets/kakuzu-islands.js" defer></script>
        </Layout>
    }
}

fn gallery_section(title: &str, demo: Element, source: &str) -> Element {
    html! {
        <section class="gallery-section">
            <h2>{ title.to_string() }</h2>
            <div class="gallery-demo">{ demo }</div>
            <pre>{ source.to_string() }</pre>
        </section>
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
                <p>{ "Server-rendered HTML. No JS by default." }</p>
                <form method="post" action="/add">
                    <Input name="entry" label="Say something" />
                    <Button label="Add" submit=true />
                </form>
            </Container>
        </Layout>
    })
});"##;

const FIRST_ISLAND: &str = r##"app.get("/", |c: Context| async move {
    c.html(html! {
        <Layout title="Counter">
            <h1>{ "Island example" }</h1>
            <Counter initial=0 />
            <script src="/assets/kakuzu-islands.js" defer></script>
        </Layout>
    })
});"##;

pub fn getting_started_page() -> Element {
    html! {
        <Layout title="Getting started - Kakuzu" description="Install the Kakuzu CLI from source, scaffold an app, add routes and pages, use islands, and build a release binary.">
            <Container>
                { site_nav("/getting-started") }
                <main id="main-content">
                <div class="page-head">
                    <span class="section-label">{ "Get started" }</span>
                    <h1>{ "From zero to a running app." }</h1>
                    <p>{ "Kakuzu is alpha and not on crates.io yet. Install the CLI from source, scaffold an app, then build with routes, pages, and islands." }</p>
                </div>

                <section class="prose-section" aria-labelledby="gs-install">
                    <h2 id="gs-install">{ "1. Install the CLI (from source)" }</h2>
                    <p>{ "You need Rust 1.88+. Clone the repo and install the " }<code>{ "kakuzu" }</code>{ " binary:" }</p>
                    <pre>{ "git clone https://github.com/utachicodes/kakuzu.git\ncd kakuzu\ncargo install --path crates/kakuzu-cli" }</pre>
                    <p>{ "Confirm the install:" }</p>
                    <pre>{ "kakuzu --version\nkakuzu --help" }</pre>
                </section>

                <section class="prose-section" aria-labelledby="gs-scaffold">
                    <h2 id="gs-scaffold">{ "2. Scaffold a project" }</h2>
                    <p>{ "Create a new app (fullstack by default), then run it:" }</p>
                    <pre>{ "kakuzu new my-app\ncd my-app\nkakuzu dev" }</pre>
                    <p>{ "Open " }<code>{ "http://localhost:3000" }</code>{ ". For a JSON-only API, use " }<code>{ "kakuzu new my-api --api" }</code>{ "." }</p>
                </section>

                <section class="prose-section" aria-labelledby="gs-route">
                    <h2 id="gs-route">{ "3. Add a route" }</h2>
                    <p>{ "Handlers take one " }<code>{ "Context" }</code>{ ". Typed params and " }<code>{ "?" }</code>{ " make bad input an explicit error instead of a panic." }</p>
                    <pre>{ FIRST_API.to_string() }</pre>
                </section>

                <section class="prose-section" aria-labelledby="gs-page">
                    <h2 id="gs-page">{ "4. Render a page" }</h2>
                    <p>{ "Pages are routes that return HTML. Forms post to normal routes and work without client JavaScript." }</p>
                    <pre>{ FIRST_PAGE.to_string() }</pre>
                </section>

                <section class="prose-section" aria-labelledby="gs-island">
                    <h2 id="gs-island">{ "5. Add an island (only when needed)" }</h2>
                    <p>{ "Use an island for interactive UI. Keep the rest of the page as server-rendered HTML. The island script is loaded only on pages that include it." }</p>
                    <pre>{ FIRST_ISLAND.to_string() }</pre>
                </section>

                <section class="prose-section" aria-labelledby="gs-build">
                    <h2 id="gs-build">{ "6. Build and deploy" }</h2>
                    <p>{ "For local development, use the dev loop. For production, build a release binary and run it." }</p>
                    <pre>{ "kakuzu dev    # rebuild and restart on change\nkakuzu build  # release binary into dist/\n./dist/my-app # run the binary" }</pre>
                    <p>{ "The deploy artifact is a single binary. Put it behind your preferred reverse proxy or platform runtime." }</p>
                </section>

                <section class="prose-section" aria-labelledby="gs-next">
                    <h2 id="gs-next">{ "Next steps" }</h2>
                    <p>{ "Read the on-site docs for routes, pages, islands, and deployment notes, or browse the built-in components." }</p>
                    <div style="display:flex;gap:.75rem;flex-wrap:wrap;margin-top:1rem;justify-content:center;">
                        <a class="btn btn-primary" href="/docs">{ "Read docs" }</a>
                        <a class="btn btn-secondary" href="/components">{ "Browse components" }</a>
                    </div>
                </section>
                </main>

                <footer class="footer">
                    <div>{ "Kakuzu — a small fullstack web framework for Rust." }</div>
                    <div class="footer-links">
                        <a href="/docs">{ "Docs" }</a>
                        <a href="/components">{ "Components" }</a>
                        <a href="https://github.com/utachicodes/kakuzu">{ "GitHub" }</a>
                    </div>
                </footer>
            </Container>
        </Layout>
    }
}

const ROUTES_DOC: &str = r##"use kakuzu::prelude::*;

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = App::new();

    app.get("/health", |c: Context| async move {
        c.json(json!({ "ok": true }))
    });

    app.get("/users/:id", |c: Context| async move {
        let id: u32 = c.param("id")?;
        c.json(json!({ "id": id }))
    });

    app.listen(3000).await
}"##;

const PAGES_DOC: &str = r##"app.get("/", |c: Context| async move {
    c.html(html! {
        <Layout title="Home">
            <Container>
                <h1>{ "Hello from Kakuzu" }</h1>
                <p>{ "Rendered on the server as HTML." }</p>
            </Container>
        </Layout>
    })
});"##;

const ISLAND_DOC: &str = r##"app.get("/counter", |c: Context| async move {
    c.html(html! {
        <Layout title="Counter">
            <h1>{ "Interactive when needed" }</h1>
            <Counter initial=0 />
            <script src="/assets/kakuzu-islands.js" defer></script>
        </Layout>
    })
});"##;

const BUILD_DOC: &str = r##"# development
kakuzu dev

# production build
kakuzu build

# run the produced binary
./dist/my-app"##;

pub fn docs_page() -> Element {
    let base = "https://github.com/utachicodes/kakuzu/blob/main";
    let guides: Vec<Element> = [
        (
            "Getting started (repo guide)",
            "Clone, run examples, scaffold a project, and learn the basic loop.",
            "README.md",
        ),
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
    ]
    .iter()
    .map(|(title, desc, path)| {
        html! {
            <div class="doc-card">
                <h3>{ title.to_string() }</h3>
                <p>{ desc.to_string() }</p>
                <a class="doc-link" href={format!("{base}/{path}")}>{ "Read on GitHub →" }</a>
            </div>
        }
    })
    .collect();

    html! {
        <Layout title="Docs - Kakuzu" description="Kakuzu docs: getting started, routes, pages, islands, build and deploy, plus status and security notes.">
            <Container>
                { site_nav("/docs") }
                <main id="main-content">
                <div class="page-head">
                    <span class="section-label">{ "Documentation" }</span>
                    <h1>{ "Build with Kakuzu." }</h1>
                    <p>{ "The essentials, on one page: routes, server-rendered pages, islands, and a single-binary build. For deeper details, the repo guides are linked below." }</p>
                </div>

                <section class="prose-section" aria-labelledby="docs-status">
                    <h2 id="docs-status">{ "Status and security" }</h2>
                    <div class="notice" role="note">
                        <p><strong>{ "Alpha: " }</strong>{ "Kakuzu is in active development. APIs and tooling may change. Do not use it for security-critical production workloads yet." }</p>
                    </div>
                    <div class="notice notice-muted" style="margin-top:.85rem;">
                        <p><strong>{ "Security note: " }</strong>{ "Security hardening is in progress. Post-quantum transport is a design goal and should be treated as experimental, not audited, and not a security guarantee until it is implemented and reviewed." }</p>
                    </div>
                </section>

                <section class="prose-section" aria-labelledby="docs-getting-started">
                    <h2 id="docs-getting-started">{ "Getting started" }</h2>
                    <p>{ "Clone the repo, run an example, and use the CLI when you want a project skeleton." }</p>
                    <pre>{ "git clone https://github.com/utachicodes/kakuzu\ncd kakuzu\ncargo run --example hello\n\n# scaffold a project\ncargo run -p kakuzu-cli -- new my-site\ncd my-site && cargo run" }</pre>
                    <p>{ "Need the full walkthrough? See " }<a href="/getting-started">{ "the getting started guide" }</a>{ "." }</p>
                </section>

                <section class="prose-section" aria-labelledby="docs-routes">
                    <h2 id="docs-routes">{ "Routes" }</h2>
                    <p>{ "Define routes with " }<code>{ "app.get" }</code>{ ", " }<code>{ "app.post" }</code>{ ", and friends. Handlers receive a " }<code>{ "Context" }</code>{ " and return " }<code>{ "Result<Response, Error>" }</code>{ ". Typed params keep bad input explicit." }</p>
                    <pre>{ ROUTES_DOC.to_string() }</pre>
                </section>

                <section class="prose-section" aria-labelledby="docs-pages">
                    <h2 id="docs-pages">{ "Pages" }</h2>
                    <p>{ "Pages are server-rendered HTML. Return " }<code>{ "c.html(html! { ... })" }</code>{ " from a route. Plain pages ship 0 bytes of JavaScript by default." }</p>
                    <pre>{ PAGES_DOC.to_string() }</pre>
                </section>

                <section class="prose-section" aria-labelledby="docs-islands">
                    <h2 id="docs-islands">{ "Islands" }</h2>
                    <p>{ "When a page needs interactivity, add an island component and include the islands script on that page. The script is small (674 B for the counter island runtime) and only loaded where you use it." }</p>
                    <pre>{ ISLAND_DOC.to_string() }</pre>
                </section>

                <section class="prose-section" aria-labelledby="docs-build">
                    <h2 id="docs-build">{ "Build and deploy" }</h2>
                    <p>{ "Develop locally with reload, then build a release binary. The deploy artifact is one binary containing the server, routes, and pages." }</p>
                    <pre>{ BUILD_DOC.to_string() }</pre>
                    <p>{ "Run the binary behind your preferred reverse proxy or platform. Configure the port with your app/environment as needed." }</p>
                </section>

                <section class="prose-section" aria-labelledby="docs-api-ref">
                    <h2 id="docs-api-ref">{ "API reference" }</h2>
                    <p>{ "There is no hosted API reference yet. Generate docs from source:" }</p>
                    <pre>{ "cargo doc --open" }</pre>
                </section>

                <div class="section-head" style="margin-top:1.5rem;">
                    <span class="section-label">{ "More guides" }</span>
                    <h2>{ "Deeper reading in the repo." }</h2>
                    <p>{ "Migration guides, design notes, and benchmarks live with the code." }</p>
                </div>
                <div class="docs-grid">{ guides }</div>
                </main>

                <footer class="footer">
                    <div>{ "Kakuzu — a small fullstack web framework for Rust." }</div>
                    <div class="footer-links">
                        <a href="/getting-started">{ "Get started" }</a>
                        <a href="/components">{ "Components" }</a>
                        <a href="https://github.com/utachicodes/kakuzu">{ "GitHub" }</a>
                    </div>
                </footer>
            </Container>
        </Layout>
    }
}

/// The marketing site app.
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
