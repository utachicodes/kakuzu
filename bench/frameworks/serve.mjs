// How fast each framework's production server answers the test page, and what it costs in memory.
// Usage: BENCH_DIR=... KAKUZU_BIN=... node serve.mjs [--only=next,kakuzu]
// Apps must already be built (run.mjs install page). See README.md for the Astro and SvelteKit adapters.
import { spawn, execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { cpus, loadavg } from "node:os";
import { join } from "node:path";

const WORK = process.env.BENCH_DIR, PORT = 4620, URL_ = `http://127.0.0.1:${PORT}/`;
const SECONDS = 4, CONNECTIONS = 32;
const APPS = {
  kakuzu: ["Kakuzu", ".", [process.env.KAKUZU_BIN]],
  next: ["Next.js", "next", ["node", "node_modules/next/dist/bin/next", "start", "-p", PORT]],
  nuxt: ["Nuxt", "nuxt", ["node", ".output/server/index.mjs"]],
  sveltekit: ["SvelteKit", "sveltekit-node", ["node", "build/index.js"]],
  "react-router": ["React Router", "react-router", ["node", "node_modules/@react-router/serve/bin.cjs", "./build/server/index.js"]],
  astro: ["Astro", "astro-node", ["node", "dist/server/entry.mjs"]],
  solidstart: ["SolidStart", "solidstart", ["node", ".output/server/index.mjs"]],
  angular: ["Angular SSR", "angular", ["node", "dist/angular/server/server.mjs"]],
};
const only = process.argv.find((a) => a.startsWith("--only="))?.slice(7).split(",") ?? Object.keys(APPS);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const env = { PATH: process.env.PATH, HOME: process.env.HOME, PORT: String(PORT), HOST: "127.0.0.1", NODE_ENV: "production", NEXT_TELEMETRY_DISABLED: "1", ASTRO_TELEMETRY_DISABLED: "1" };

// Resident memory of the server and everything it started, in MB.
function memory(root) {
  const rows = execFileSync("ps", ["-axo", "pid=,ppid=,rss="], { encoding: "utf8" }).trim().split("\n").map((l) => l.trim().split(/\s+/).map(Number));
  const mine = new Set([root]);
  for (let grew = true; grew; ) { grew = false; for (const [p, pp] of rows) if (mine.has(pp) && !mine.has(p)) { mine.add(p); grew = true; } }
  return +(rows.filter(([p]) => mine.has(p)).reduce((n, r) => n + r[2], 0) / 1024).toFixed(1);
}
// Asynchronous, so the server's output keeps draining. Two workers, or the client is the limit.
const load = (seconds) => new Promise((ok, no) => {
  const p = spawn("autocannon", ["-j", "-w", 2, "-c", CONNECTIONS, "-d", seconds, URL_].map(String), { stdio: ["ignore", "pipe", "ignore"] });
  let out = ""; p.stdout.on("data", (d) => (out += d)); p.on("error", no); p.on("close", () => ok(JSON.parse(out)));
});

const results = [];
for (const id of only) {
  const [name, dir, cmd] = APPS[id];
  if (await fetch(URL_).then(() => true, () => false)) throw new Error(`port ${PORT} is in use`);
  const began = performance.now();
  const server = spawn(cmd[0], cmd.slice(1).map(String), { cwd: join(WORK, dir), env, stdio: "ignore" });
  try {
    let html = "";
    for (let i = 0; i < 1500 && !html; i++) { html = await fetch(URL_).then((r) => (r.ok ? r.text() : ""), () => ""); if (!html) await sleep(5); }
    const startMs = Math.round(performance.now() - began);
    if (!html.includes("<h1") || !html.includes("one heading and one paragraph")) throw new Error(`${name} did not serve the page`);
    await load(2);
    const r = await load(SECONDS);
    if (r.non2xx || r.errors || r.timeouts) throw new Error(`${name}: ${r.non2xx} bad answers, ${r.errors} errors`);
    results.push({ id, name, requestsPerSecond: Math.round(r.requests.average), p99Ms: r.latency.p99, memoryMB: memory(server.pid), startMs });
    console.log(JSON.stringify(results.at(-1)));
  } finally { const gone = new Promise((r) => server.once("exit", r)); server.kill(); await Promise.race([gone, sleep(3000)]); if (server.exitCode === null) server.kill("SIGKILL"); }
}
if (only.length === Object.keys(APPS).length)
  writeFileSync(join(import.meta.dirname, "servers.json"), JSON.stringify({ date: new Date().toISOString().slice(0, 10), cpu: cpus()[0].model, node: process.version, connections: CONNECTIONS, seconds: SECONDS, load: loadavg()[0], results }, null, 2) + "\n");
