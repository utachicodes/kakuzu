// Opens the starter in Chrome, Firefox and WebKit, the engine of Safari, and watches its live page.
//   STARTER_BIN=./app node check-browsers.mjs            needs `playwright` and its three browsers
// Kakuzu itself needs none of this. It is only for testing.
import { spawn, execFileSync } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import http from 'node:http';
import http2 from 'node:http2';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
// Playwright lives wherever it was installed, not in this folder.
const playwright = createRequire(join(process.env.PLAYWRIGHT_FROM ?? process.cwd(), 'x.js'))('playwright');
const only = process.argv[2];
let bad = false;

if (!only) {
  const runs = ['chromium', 'firefox', 'webkit'].map((name, i) => new Promise(done => {
    const child = spawn(process.execPath, [fileURLToPath(import.meta.url), name, String(4700 + i * 10)], { stdio: ['ignore', 'pipe', 'inherit'] });
    let said = '';
    child.stdout.on('data', d => said += d);
    child.on('exit', code => { process.stdout.write(said); if (code) bad = true; done(); });
  }));
  await Promise.all(runs);
  process.exit(bad ? 1 : 0);
}

const port = Number(process.argv[3]);
const sleep = ms => new Promise(r => setTimeout(r, ms));
const is = (what, ok, got) => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${only}: ${what}${ok ? '' : ' ' + JSON.stringify(got)}`); if (!ok) bad = true; };
const within = (p, ms) => Promise.race([p, new Promise((_, no) => setTimeout(() => no(new Error(`no reply in ${ms} ms`)), ms))]);
const until = async (test, ms = 8000) => {
  const start = Date.now();
  while (Date.now() - start < ms) { try { if (await test()) return Date.now() - start; } catch {} await sleep(30); }
  return -1;
};
const tmp = mkdtempSync(join(tmpdir(), 'browsers-'));
cpSync(join(here, 'starter/public'), join(tmp, 'public'), { recursive: true });
execFileSync('openssl', ['req', '-x509', '-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:prime256v1', '-nodes', '-days', '2', '-keyout', join(tmp, 'key'), '-out', join(tmp, 'cert'), '-subj', '/CN=localhost', '-addext', 'subjectAltName=DNS:localhost'], { stdio: 'ignore' });
const { SITE_URL, ...env } = process.env;
const app = spawn(process.env.STARTER_BIN, [], { cwd: tmp, env: { ...env, PORT: port }, stdio: 'ignore' });

// A proxy that does HTTPS and HTTP/2 and passes each piece on as it comes.
const proxy = http2.createSecureServer({ key: readFileSync(join(tmp, 'key')), cert: readFileSync(join(tmp, 'cert')), allowHTTP1: true }, (q, s) => {
  const headers = Object.fromEntries(Object.entries(q.headers).filter(([k]) => !k.startsWith(':')));
  headers.host = q.headers[':authority'] ?? q.headers.host;
  headers['x-forwarded-for'] = '192.0.2.1';
  const r = http.request({ port, path: q.url, method: q.method, headers }, a => {
    const { connection, 'keep-alive': _k, 'transfer-encoding': _t, ...rest } = a.headers;
    s.writeHead(a.statusCode, rest);
    a.on('data', d => s.write(d));
    a.on('end', () => s.end());
    a.on('error', () => s.end());
  });
  r.on('error', () => { try { s.writeHead(502); s.end(); } catch {} });
  s.on('close', () => r.destroy());
  q.pipe(r);
}).listen(port + 1);
proxy.on('sessionError', () => {});

let browser;
const finish = () => { app.kill('SIGKILL'); setTimeout(() => process.exit(bad ? 1 : 0), 4000); browser?.close().finally(() => { rmSync(tmp, { recursive: true, force: true }); process.exit(bad ? 1 : 0); }); };
setTimeout(() => { is('finishes in two minutes', false); finish(); }, 120000);

// What a person sees of the live part, and nothing they do not.
const seen = page => within(page.evaluate(() => [...document.querySelectorAll('.kakuzu-now, .kakuzu-lost')]
  .filter(e => { const s = getComputedStyle(e); return s.display !== 'none' && s.visibility !== 'hidden'; })
  .map(e => e.innerText.replace(/\s+/g, ' ').trim())), 2500);
const shows = async (page, words) => (await seen(page)).join('|').includes(words);
const enter = async (page, base, path) => {
  await page.goto(base + path);
  await page.fill('[name=email]', 'ada@example.com');
  await page.fill('[name=password]', 'correct horse battery');
  await page.click('.form button');
  return await until(() => page.url().endsWith('/account')) >= 0;
};

try {
  await sleep(1500);
  // FIREFOX_HOME: macOS may not let a test write to the real one.
  const home = process.env.FIREFOX_HOME;
  browser = await playwright[only].launch(only === 'firefox' && home ? { env: { ...process.env, HOME: home, CFFIXED_USER_HOME: home } } : {});
  const local = `http://localhost:${port}`;
  const laptop = await browser.newContext();
  const first = await laptop.newPage();
  is('signs up on http://localhost', await enter(first, local, '/signup'), first.url());
  await first.goto(local + '/notes', { waitUntil: 'commit' });
  await first.fill('[name=title]', 'Eggs');
  await first.locator('.form button').click();
  is('and hears that a note was saved', await until(() => first.locator('.notice', { hasText: 'Note saved.' }).isVisible()) >= 0);
  await first.goto(local + '/account');
  await first.click('text=Sign out');
  await until(() => new URL(first.url()).pathname === '/');
  await first.goto(local + '/account');
  is('and signs out', first.url().endsWith('/login'), first.url());

  const safe = `https://localhost:${port + 1}`;
  const c = await browser.newContext({ ignoreHTTPSErrors: true });
  const one = await c.newPage();
  is('signs in over HTTPS', await enter(one, safe, '/login'), one.url());
  is('with cookies that need it', (await c.cookies()).every(k => k.secure && k.name.startsWith('__Host-')), await c.cookies());
  await one.goto(safe + '/notes', { waitUntil: 'commit' });
  is('a live part shows before the page is finished', await until(() => shows(one, 'Eggs')) >= 0, await seen(one));
  await one.locator('[name=title]').click();
  await one.keyboard.type('half a tit');
  const two = await c.newPage();
  await two.goto(safe + '/notes', { waitUntil: 'commit' });
  await two.fill('[name=title]', 'Milk');
  await two.locator('.form button').click();
  const took = await until(() => shows(one, 'Milk'));
  is('an update appears in the other window', took >= 0 && took < 2000, took);
  is('and only the newest version', (await seen(one)).length === 1, await seen(one));
  await one.keyboard.type('le');
  const typed = await one.locator('[name=title]').inputValue();
  is('typing goes on where it was', typed === 'half a title', typed);
  const tree = await one.locator('body').ariaSnapshot({ timeout: 5000 });
  is('a screen reader finds it once', tree.split('heading "Milk"').length === 2 && tree.split('heading "Eggs"').length === 2 && !tree.includes('Connection lost'), tree);
  const three = await c.newPage();
  await three.goto(safe + '/account');
  await three.click('text=Sign out');
  is('signing out clears every window', await until(async () => await shows(one, 'no longer available') && !await shows(one, 'Milk')) >= 0, await seen(one));
  await enter(three, safe, '/login');
  const four = await c.newPage();
  await four.goto(safe + '/notes', { waitUntil: 'commit' });
  await until(() => shows(four, 'Milk'));
  await sleep(17000);
  is('no alarm while the server is well', !await shows(four, 'Connection lost'), await seen(four));
  app.kill('SIGSTOP');
  is('a silent server is noticed', await until(() => shows(four, 'Connection lost'), 46000) >= 0, await seen(four));
  is('and what was there stays', await shows(four, 'Milk'), await seen(four));
} catch (e) {
  is('runs to the end', false, e.message);
}
finish();
