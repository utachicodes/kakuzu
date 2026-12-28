// Usage: node run.mjs [install] [page] [time] [report] [--only=next,nuxt]
// No step given: all of them, in order. Needs macOS or Linux, Node, npm and Chrome.
// BENCH_DIR is where apps are installed and built. CHROME is the browser binary.
import { spawn, execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { cpus, loadavg, release, tmpdir, totalmem } from "node:os";
import { dirname, join } from "node:path";
import { launch, measurePage } from "./chrome.mjs";

const HERE = import.meta.dirname;
const WORK = process.env.BENCH_DIR ?? join(tmpdir(), "framework-bench");
const OUT = join(HERE, "results.json");
const PORT = Number(process.env.BENCH_PORT ?? 4610);
// A short allowlist, not the caller's whole environment: some of these tools change behaviour
// when they see editor, CI or automation variables.
const ENV = {
  ...Object.fromEntries(["PATH", "HOME", "USER", "SHELL", "TMPDIR", "LANG"].filter((k) => process.env[k]).map((k) => [k, process.env[k]])),
  CI: "1", PORT: String(PORT), HOST: "127.0.0.1",
  NEXT_TELEMETRY_DISABLED: "1", NUXT_TELEMETRY_DISABLED: "1", ASTRO_TELEMETRY_DISABLED: "1", NG_CLI_ANALYTICS: "false",
};

const vitePreview = ["npx", "vite", "preview", "--port", PORT, "--strictPort", "--host", "127.0.0.1"];
// clean: build output and caches. Removed before every timed build.
const APPS = {
  next: { name: "Next.js (App Router)", pkg: "next", also: ["react"], clean: [".next"], serve: ["npx", "next", "start", "-p", PORT, "-H", "127.0.0.1"] },
  nuxt: { name: "Nuxt", pkg: "nuxt", also: ["vue"], clean: [".nuxt", ".output"], serve: ["node", ".output/server/index.mjs"] },
  sveltekit: { name: "SvelteKit", pkg: "@sveltejs/kit", also: ["svelte", "vite"], clean: [".svelte-kit"], serve: vitePreview },
  "react-router": { name: "React Router (framework mode)", pkg: "react-router", also: ["react", "vite"], clean: ["build", ".react-router"], serve: ["npx", "react-router-serve", "./build/server/index.js"] },
  astro: { name: "Astro", pkg: "astro", also: ["vite"], clean: ["dist", ".astro"], serve: ["npx", "astro", "preview", "--port", PORT, "--host", "127.0.0.1"] },
  solidstart: { name: "SolidStart", pkg: "@solidjs/start", also: ["solid-js", "nitro", "vite"], clean: [".output", "dist", ".nitro"], serve: ["node", ".output/server/index.mjs"] },
  angular: { name: "Angular (SSR)", pkg: "@angular/core", also: ["@angular/ssr", "@angular/build"], clean: ["dist", ".angular"], serve: ["node", "dist/angular/server/server.mjs"] },
  "vite-react": { name: "Vite + React (SPA)", pkg: "react", also: ["vite"], clean: ["dist"], serve: vitePreview, bundleOnly: ["npx", "vite", "build"] },
  "vite-vue": { name: "Vite + Vue (SPA)", pkg: "vue", also: ["vite"], clean: ["dist"], serve: vitePreview, bundleOnly: ["npx", "vite", "build"] },
};
const CACHES = ["node_modules/.cache", "node_modules/.vite", "node_modules/.tmp", "node_modules/.astro", "node_modules/.nitro"];

// Not the default setup. Each edits files, rebuilds, measures, then restores the files.
const replaceIn = (from, to) => (s) => { if (!s.includes(from)) throw new Error(`variant text not found: ${from}`); return s.replace(from, to); };
const VARIANTS = {
  next: [{ id: "no-cache-components", what: "next.config.ts without cacheComponents and partialPrefetching", edits: {
    "next.config.ts": (s) => replaceIn("  partialPrefetching: true,\n", "")(replaceIn("  cacheComponents: true,\n", "")(s)) } }],
  nuxt: [{ id: "no-scripts", what: "features.noScripts: true in nuxt.config.ts", edits: {
    "nuxt.config.ts": replaceIn("compatibilityDate:", "features: { noScripts: true },\n  compatibilityDate:") } },
  { id: "with-pages", what: "page moved to app/pages/index.vue, which turns the router on", edits: {
    "app/app.vue": () => "<template>\n  <NuxtPage />\n</template>\n",
    "app/pages/index.vue": () => readFileSync(join(HERE, "fixtures/nuxt/app/app.vue"), "utf8") } }],
  sveltekit: [{ id: "csr-false", what: "export const csr = false in +page.ts", edits: {
    "src/routes/+page.ts": () => "export const csr = false;\n" } }],
  "react-router": [{ id: "no-scripts", what: "`<Scripts />` and `<ScrollRestoration />` left out of root.tsx", edits: {
    "app/root.tsx": (s) => ["  Scripts,\n", "  ScrollRestoration,\n", "        <ScrollRestoration />\n", "        <Scripts />\n"].reduce((t, x) => replaceIn(x, "")(t), s) } }],
};

const args = process.argv.slice(2);
const only = args.find((a) => a.startsWith("--only="))?.slice(7).split(",") ?? Object.keys(APPS);
const steps = args.filter((a) => !a.startsWith("--"));
const doing = (s) => steps.length === 0 || steps.includes(s);
const results = existsSync(OUT) ? JSON.parse(readFileSync(OUT, "utf8")) : { frameworks: {} };
const save = () => writeFileSync(OUT, JSON.stringify(results, null, 2) + "\n");
const readJson = (f) => JSON.parse(readFileSync(f, "utf8"));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const median = (a) => [...a].sort((x, y) => x - y)[a.length >> 1];
const entry = (id) => (results.frameworks[id] ??= { name: APPS[id].name });

function sh(dir, cmd, argv, timeout = 600_000) {
  const t = performance.now();
  try {
    execFileSync(cmd, argv.map(String), { cwd: dir, env: ENV, stdio: ["ignore", "pipe", "pipe"], timeout, maxBuffer: 1e8 });
  } catch (e) {
    throw new Error(`${cmd} ${argv.join(" ")} failed in ${dir}\n${String(e.stdout).slice(-3000)}\n${String(e.stderr).slice(-3000)}`);
  }
  return performance.now() - t;
}
const clean = (id) => [...APPS[id].clean, ...CACHES].forEach((p) => rmSync(join(WORK, id, p), { recursive: true, force: true }));
const build = (id) => { clean(id); return sh(join(WORK, id), "npm", ["run", "build"]); };

function install(id) {
  const src = join(HERE, "fixtures", id), dir = join(WORK, id), e = entry(id);
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dirname(dir), { recursive: true });
  cpSync(src, dir, { recursive: true });
  const locked = existsSync(join(src, "package-lock.json"));
  sh(dir, "npm", [locked ? "ci" : "install", "--no-audit", "--no-fund"]);
  if (!locked) cpSync(join(dir, "package-lock.json"), join(src, "package-lock.json"));
  // Size is taken right after install, before any build can write caches into node_modules.
  const kb = Number(execFileSync("du", ["-sk", join(dir, "node_modules")], { encoding: "utf8" }).split("\t")[0]);
  const count = (f) => Object.keys(readJson(f).packages).filter((k) => k.includes("node_modules/")).length;
  const version = (p) => readJson(join(dir, "node_modules", p, "package.json")).version;
  e.version = version(APPS[id].pkg);
  e.package = APPS[id].pkg;
  e.related = Object.fromEntries(APPS[id].also.map((p) => [p, version(p)]));
  e.nodeModules = {
    mb: Math.round(kb / 102.4) / 10, kb,
    packagesInstalled: count(join(dir, "node_modules/.package-lock.json")),
    packagesInLockfile: count(join(dir, "package-lock.json")),
  };
}

async function page(id, chrome) {
  const dir = join(WORK, id), url = `http://127.0.0.1:${PORT}/`;
  if (await fetch(url).then(() => true, () => false)) throw new Error(`port ${PORT} is already in use`);
  const [cmd, ...argv] = APPS[id].serve;
  let log = "";
  // detached: own process group, so npx and its child stop together.
  const server = spawn(cmd, argv.map(String), { cwd: dir, env: { ...ENV, NODE_ENV: "production" }, detached: true });
  server.stdout.on("data", (d) => (log += d));
  server.stderr.on("data", (d) => (log += d));
  try {
    let up = false;
    for (let i = 0; i < 150 && !up; i++) { up = await fetch(url).then((r) => r.ok, () => false); if (!up) await sleep(200); }
    if (!up) throw new Error(`server for ${id} did not answer 200 on /\n${log.slice(-3000)}`);
    const a = await measurePage(chrome, url), b = await measurePage(chrome, url);
    if (a.jsRaw !== b.jsRaw || a.jsFiles !== b.jsFiles) a.errors.push(`second load differs: ${b.jsFiles} files, ${b.jsRaw} bytes`);
    return a;
  } finally {
    const gone = new Promise((r) => server.once("exit", r));
    try { process.kill(-server.pid, "SIGTERM"); } catch {}
    await Promise.race([gone, sleep(4000)]);
    try { process.kill(-server.pid, "SIGKILL"); } catch {}
    await sleep(300);
  }
}

async function variants(id, chrome) {
  const e = entry(id);
  e.variants = [];
  for (const v of VARIANTS[id] ?? []) {
    const dir = join(WORK, id), before = {};
    for (const [f, edit] of Object.entries(v.edits)) {
      const p = join(dir, f);
      before[p] = existsSync(p) ? readFileSync(p, "utf8") : null;
      mkdirSync(dirname(p), { recursive: true });
      writeFileSync(p, edit(before[p] ?? ""));
    }
    try {
      build(id);
      e.variants.push({ id: v.id, what: v.what, page: await page(id, chrome) });
    } finally {
      for (const [p, s] of Object.entries(before)) {
        if (s !== null) { writeFileSync(p, s); continue; }
        rmSync(p);
        // An empty folder left behind, such as app/pages, could change the next build.
        if (readdirSync(dirname(p)).length === 0) rmSync(dirname(p), { recursive: true });
      }
    }
  }
}

function time(id) {
  const e = entry(id), dir = join(WORK, id);
  const runs = (fn) => { fn(); const ms = [fn(), fn(), fn()].map(Math.round); return { medianMs: median(ms), runsMs: ms }; };
  const before = loadavg()[0];
  e.build = { command: readJson(join(dir, "package.json")).scripts.build, ...runs(() => build(id)), loadBefore: Number(before.toFixed(2)), loadAfter: Number(loadavg()[0].toFixed(2)) };
  if (APPS[id].bundleOnly) {
    const [c, ...a] = APPS[id].bundleOnly;
    e.build.bundleOnly = { command: APPS[id].bundleOnly.slice(1).join(" "), ...runs(() => { clean(id); return sh(dir, c, a); }) };
  }
}

function report() {
  const n = (x) => x.toLocaleString("en-US"), rows = [], vrows = [];
  for (const id of Object.keys(APPS)) {
    const e = results.frameworks[id];
    if (!e?.page) { rows.push(`| ${APPS[id].name} | not measured |`); continue; }
    const p = e.page;
    rows.push(`| ${e.name} | ${e.version} | ${n(p.jsRaw)} | ${n(p.jsGzip)} | ${n(p.inlineJsRaw)} | ${n(p.htmlRaw)} | ${n(e.nodeModules.mb)} | ${n(e.nodeModules.packagesInstalled)} | ${e.build ? (e.build.medianMs / 1000).toFixed(2) : "-"} |`);
    for (const v of e.variants ?? []) vrows.push(`| ${e.name} | ${v.what} | ${n(v.page.jsRaw)} | ${n(v.page.jsGzip)} | ${n(v.page.inlineJsRaw)} |`);
  }
  console.log("| Framework | Version | JS files, raw B | JS files, gzip B | Inline JS, raw B | HTML, raw B | node_modules, MB | Packages | Build, s |\n|---|---|---:|---:|---:|---:|---:|---:|---:|\n" + rows.join("\n"));
  console.log("\n| Framework | Change | JS files, raw B | JS files, gzip B | Inline JS, raw B |\n|---|---|---:|---:|---:|\n" + vrows.join("\n"));
}

async function each(label, fn) {
  for (const id of only) {
    process.stderr.write(`${label} ${id}\n`);
    try { await fn(id); delete entry(id).notMeasured?.[label]; }
    catch (err) { (entry(id).notMeasured ??= {})[label] = String(err.message).slice(0, 600); console.error(err.message); process.exitCode = 1; }
    if (entry(id).notMeasured && !Object.keys(entry(id).notMeasured).length) delete entry(id).notMeasured;
    save();
  }
}

if (steps.length === 0 || steps.some((s) => s !== "report")) {
  results.date = new Date().toISOString().slice(0, 10);
  results.machine = { cpu: cpus()[0].model, cores: cpus().length, ramGB: Math.round(totalmem() / 2 ** 30), os: `${process.platform} ${release()} ${process.arch}` };
  results.node = process.version;
  results.npm = execFileSync("npm", ["-v"], { encoding: "utf8" }).trim();
}
if (doing("install")) await each("install", install);
if (doing("page")) {
  const chrome = await launch();
  results.browser = chrome.version;
  try {
    await each("page", async (id) => { build(id); entry(id).page = await page(id, chrome); });
    await each("variants", (id) => variants(id, chrome));
  } finally { await chrome.close(); }
}
if (doing("time")) await each("time", time);
if (doing("report")) report();
