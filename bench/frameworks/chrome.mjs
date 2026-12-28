// Minimal Chrome DevTools Protocol client. No npm dependencies.
import { spawn } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { gzipSync } from "node:zlib";

const CHROME = process.env.CHROME ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
export const gz = (buf) => (buf.length ? gzipSync(buf, { level: 9 }).length : 0);

export async function launch() {
  const profile = mkdtempSync(join(tmpdir(), "bench-chrome-"));
  const proc = spawn(CHROME, [
    "--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`,
    "--no-first-run", "--no-default-browser-check", "--disable-extensions",
    "--disable-background-networking", "about:blank",
  ], { stdio: "ignore" });
  const portFile = join(profile, "DevToolsActivePort");
  for (let i = 0; i < 100 && !existsSync(portFile); i++) await sleep(100);
  await sleep(200);
  const [port, path] = readFileSync(portFile, "utf8").trim().split("\n");
  const ws = new WebSocket(`ws://127.0.0.1:${port}${path}`);
  await new Promise((ok, no) => { ws.onopen = ok; ws.onerror = no; });
  let id = 0;
  const pending = new Map(), listeners = new Map();
  ws.onmessage = ({ data }) => {
    const m = JSON.parse(data);
    if (m.id) {
      const { ok, no } = pending.get(m.id);
      pending.delete(m.id);
      m.error ? no(new Error(m.error.message)) : ok(m.result);
    } else listeners.get(m.sessionId)?.(m);
  };
  const send = (method, params = {}, sessionId) => new Promise((ok, no) => {
    pending.set(++id, { ok, no });
    ws.send(JSON.stringify({ id, method, params, sessionId }));
  });
  return {
    version: (await send("Browser.getVersion")).product,
    send, listeners,
    async close() {
      const gone = new Promise((r) => proc.once("exit", r));
      await send("Browser.close").catch(() => {});
      await Promise.race([gone, sleep(5000)]);
      if (proc.exitCode === null) proc.kill("SIGKILL");
      rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
    },
  };
}

// Loads url in a fresh, cache-less browser context and accounts for every script byte.
export async function measurePage(chrome, url, { settleMs = 3000 } = {}) {
  const { send, listeners } = chrome;
  const { browserContextId } = await send("Target.createBrowserContext");
  const { targetId } = await send("Target.createTarget", { url: "about:blank", browserContextId });
  const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
  const reqs = new Map(), errors = [];
  let last = Date.now();
  listeners.set(sessionId, ({ method, params: p }) => {
    if (method === "Network.requestWillBeSent") {
      last = Date.now();
      reqs.set(p.requestId, { url: p.request.url, type: p.type, initiator: p.initiator?.type });
    } else if (method === "Network.responseReceived") {
      Object.assign(reqs.get(p.requestId) ?? {}, { type: p.type, mime: p.response.mimeType, status: p.response.status, encoding: p.response.headers["content-encoding"] ?? p.response.headers["Content-Encoding"] ?? null });
    } else if (method === "Network.loadingFinished") {
      last = Date.now();
      Object.assign(reqs.get(p.requestId) ?? {}, { done: true, transferred: p.encodedDataLength });
    } else if (method === "Network.loadingFailed") {
      Object.assign(reqs.get(p.requestId) ?? {}, { failed: p.errorText });
    } else if (method === "Runtime.exceptionThrown") {
      errors.push(p.exceptionDetails.exception?.description ?? p.exceptionDetails.text);
    } else if (method === "Runtime.consoleAPICalled" && p.type === "error") {
      errors.push(p.args.map((a) => a.value ?? a.description).join(" "));
    }
  });
  const S = (m, p) => send(m, p, sessionId);
  await S("Network.enable", { maxTotalBufferSize: 1e8, maxResourceBufferSize: 5e7 });
  await S("Runtime.enable");
  await S("Page.enable");
  await S("Network.setCacheDisabled", { cacheDisabled: true });
  await S("Page.navigate", { url });
  const start = Date.now();
  // Quiet for settleMs, so idle-time prefetches are counted too.
  while (Date.now() - last < settleMs && Date.now() - start < 30000) await sleep(100);

  const evaluate = async (expression) => {
    const r = await S("Runtime.evaluate", { expression, returnByValue: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description);
    return r.result.value;
  };
  const isJs = (r) => r.type === "Script" || /javascript|ecmascript/.test(r.mime ?? "");
  const body = async (reqId) => {
    const { body, base64Encoded } = await S("Network.getResponseBody", { requestId: reqId });
    return Buffer.from(body, base64Encoded ? "base64" : "utf8");
  };
  let html;
  const scripts = [], other = [];
  for (const [reqId, r] of reqs) {
    if (r.type === "Document" && !html) { html = await body(reqId); continue; }
    if (r.url.startsWith("data:")) continue;
    if (!isJs(r)) { other.push({ url: r.url.replace(url, "/"), type: r.type, status: r.status, failed: r.failed }); continue; }
    if (r.failed || r.status !== 200) { errors.push(`script ${r.url}: ${r.failed ?? r.status}`); continue; }
    // Second source: fetch the file directly, and compare with what the browser reports.
    const direct = Buffer.from(await (await fetch(r.url)).arrayBuffer());
    let viaBrowser = null;
    try { viaBrowser = (await body(reqId)).length; } catch { /* unused preload: body not kept */ }
    if (viaBrowser !== null && viaBrowser !== direct.length) errors.push(`size mismatch for ${r.url}: browser ${viaBrowser}, fetch ${direct.length}`);
    scripts.push({ url: r.url.replace(url, "/"), raw: direct.length, gzip: gz(direct), checkedInBrowser: viaBrowser !== null, transferred: r.transferred, encoding: r.encoding });
  }
  // Parse the served HTML, not the live DOM, so scripts injected at runtime are not confused with inline ones.
  const parsed = await evaluate(`(() => {
    const d = new DOMParser().parseFromString(${JSON.stringify(html.toString("utf8"))}, "text/html");
    const js = /^(|module|text\\/javascript|application\\/javascript)$/i;
    const inline = [...d.querySelectorAll("script:not([src])")].map(s => ({ type: s.type, text: s.textContent }));
    return { js: inline.filter(s => js.test(s.type)).map(s => s.text), data: inline.filter(s => !js.test(s.type)).map(s => s.text),
      h1: d.querySelector("h1")?.textContent ?? null };
  })()`);
  const live = await evaluate(`({ h1: document.querySelector("h1")?.textContent ?? null, p: document.querySelectorAll("p").length })`);
  listeners.delete(sessionId);
  await send("Target.disposeBrowserContext", { browserContextId });

  const sum = (a, k) => a.reduce((n, x) => n + x[k], 0);
  const inlineJs = Buffer.from(parsed.js.join("\n")), inlineData = Buffer.from(parsed.data.join("\n"));
  return {
    jsFiles: scripts.length,
    jsRaw: sum(scripts, "raw"), jsGzip: sum(scripts, "gzip"),
    inlineScripts: parsed.js.length, inlineJsRaw: Buffer.byteLength(parsed.js.join("")), inlineJsGzip: gz(inlineJs),
    inlineDataRaw: Buffer.byteLength(parsed.data.join("")), inlineDataGzip: gz(inlineData),
    htmlRaw: html.length, htmlGzip: gz(html),
    h1InServedHtml: parsed.h1 === "Hello", rendered: live.h1 === "Hello" && live.p === 1,
    errors, scripts, otherRequests: other,
  };
}
