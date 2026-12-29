// Opens the starter in Chrome, Firefox and WebKit, the engine of Safari, and watches its live page.
//   STARTER_BIN=./app node check-browsers.mjs            needs `playwright` and its three browsers
//   STARTER_BIN=./app node check-browsers.mjs webkit     only that one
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

if (!['chromium', 'firefox', 'webkit'].includes(only)) { console.error(`there is no '${only}'. Use chromium, firefox or webkit`); process.exit(2); }
const port = Number(process.argv[3] ?? 4700);
const sleep = ms => new Promise(r => setTimeout(r, ms));
const is = (what, ok, got) => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${only}: ${what}${ok ? '' : ' ' + JSON.stringify(got)}`); if (!ok) bad = true; };
const within = (p, ms) => Promise.race([p, new Promise((_, no) => setTimeout(() => no(new Error(`no reply in ${ms} ms`)), ms))]);
const until = async (test, ms = 8000) => {
  const start = Date.now();
  while (Date.now() - start < ms) { try { if (await test()) return Date.now() - start; } catch {} await sleep(30); }
  return -1;
};
const tmp = mkdtempSync(join(tmpdir(), 'browsers-'));
execFileSync('openssl', ['req', '-x509', '-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:prime256v1', '-nodes', '-days', '2', '-keyout', join(tmp, 'key'), '-out', join(tmp, 'cert'), '-subj', '/CN=localhost', '-addext', 'subjectAltName=DNS:localhost'], { stdio: 'ignore' });
const { SITE_URL, ...env } = process.env;
const apps = [];

// Starts the app with a database of its own. In front of it goes a proxy that does HTTPS and HTTP/2 and passes each
// piece on as it comes.
const serve = port => {
  const home = join(tmp, String(port));
  cpSync(join(here, 'starter/public'), join(home, 'public'), { recursive: true });
  const app = spawn(process.env.STARTER_BIN, [], { cwd: home, env: { ...env, PORT: port }, stdio: 'ignore' });
  apps.push(app);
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
  return app;
};

let browser;
const finish = () => { for (const a of apps) a.kill('SIGKILL'); setTimeout(() => process.exit(bad ? 1 : 0), 4000); browser?.close().finally(() => { rmSync(tmp, { recursive: true, force: true }); process.exit(bad ? 1 : 0); }); };
setTimeout(() => { is('finishes in two and a half minutes', false); finish(); }, 150000);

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

const menu = page => page.locator('.kakuzu-menu');
const signOut = async page => { await page.click('nav .kakuzu-open'); await page.click('text=Sign out'); };

// The browser waits 40 seconds before it says that a server went silent, so this runs beside everything else.
const silence = async () => {
  const app = serve(port + 5);
  await sleep(1500);
  const safe = `https://localhost:${port + 6}`;
  const page = await (await browser.newContext({ ignoreHTTPSErrors: true })).newPage();
  is('signs up on a second server', await enter(page, safe, '/signup'), page.url());
  await page.goto(safe + '/notes', { waitUntil: 'commit' });
  await page.fill('[name=title]', 'Milk');
  await page.locator('.form button').click();
  is('that shows its note', await until(() => shows(page, 'Milk')) >= 0, await seen(page));
  await sleep(17000);
  is('no alarm while the server is well', !await shows(page, 'Connection lost'), await seen(page));
  app.kill('SIGSTOP');
  is('a silent server is noticed', await until(() => shows(page, 'Connection lost'), 46000) >= 0, await seen(page));
  is('and what was there stays', await shows(page, 'Milk'), await seen(page));
};

let waiting;
try {
  serve(port);
  await sleep(1500);
  // FIREFOX_HOME: macOS may not let a test write to the real one.
  const home = process.env.FIREFOX_HOME;
  browser = await playwright[only].launch(only === 'firefox' && home ? { env: { ...process.env, HOME: home, CFFIXED_USER_HOME: home } } : {});
  waiting = silence().catch(e => is('the silent server runs to the end', false, e.message));
  const local = `http://localhost:${port}`;
  const laptop = await browser.newContext();
  const first = await laptop.newPage();
  is('signs up on http://localhost', await enter(first, local, '/signup'), first.url());
  await first.goto(local + '/notes', { waitUntil: 'commit' });
  await first.fill('[name=title]', 'Eggs');
  await first.locator('.form button').click();
  is('and hears that a note was saved', await until(() => first.locator('.notice', { hasText: 'Note saved.' }).isVisible()) >= 0);
  await first.click('nav .kakuzu-open');
  is('a menu opens', await until(() => menu(first).isVisible()) >= 0);
  const button = await first.locator('nav .kakuzu-open').boundingBox();
  const list = await menu(first).boundingBox();
  is('next to its button', Math.abs(list.y - button.y - button.height) < 30 && list.x >= 0 && list.x + list.width <= first.viewportSize().width, { button, list });
  await first.keyboard.press('Escape');
  is('and Escape closes it', await until(() => menu(first).isHidden()) >= 0);
  await first.click('nav .kakuzu-open');
  await first.mouse.click(5, 400);
  is('or a click elsewhere', await until(() => menu(first).isHidden()) >= 0);
  const box = first.locator('.kakuzu-dialog');
  const ask = first.locator('.kakuzu-open', { hasText: 'Delete all notes' });
  await ask.click();
  is('a dialog opens', await until(() => box.isVisible()) >= 0);
  is('over a page that waits', await within(box.evaluate(d => d.matches(':modal')), 2500));
  is('with its title read out', (await box.ariaSnapshot({ timeout: 5000 })).includes('dialog "Delete every note?"'), await box.ariaSnapshot({ timeout: 5000 }));
  for (let i = 0; i < 6; i++) await first.keyboard.press('Tab');
  is('and the keyboard stays inside', await within(box.evaluate(d => { const at = d.getRootNode().activeElement; return !at || at === document.body || d.contains(at); }), 2500));
  await first.keyboard.press('Escape');
  is('Escape closes it', await until(() => box.isHidden()) >= 0);
  // Safari gives a button no focus when a mouse clicks it, so this one is opened by keyboard.
  await ask.focus();
  await first.keyboard.press('Enter');
  await until(() => box.isVisible());
  await first.keyboard.press('Escape');
  await until(() => box.isHidden());
  is('and the button has focus again', await within(ask.evaluate(b => b.getRootNode().activeElement === b), 2500));
  await ask.click();
  await box.locator('.kakuzu-close').click();
  is('so does its button', await until(() => box.isHidden()) >= 0);
  await ask.click();
  await first.mouse.click(5, 5);
  is('or a click beside it', await until(() => box.isHidden()) >= 0);
  is('nothing was deleted yet', await shows(first, 'Eggs'), await seen(first));
  await ask.click();
  await box.locator('text=Yes, delete them all').click();
  is('its form works', await until(() => shows(first, 'No notes yet')) >= 0, await seen(first));
  await first.fill('[name=title]', 'Eggs');
  await first.locator('.form button').click();
  await until(() => shows(first, 'Eggs'));
  await first.goto(local + '/account');
  await signOut(first);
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
  await signOut(three);
  is('signing out clears every window', await until(async () => await shows(one, 'no longer available') && !await shows(one, 'Milk')) >= 0, await seen(one));
  is('and signing in again works', await enter(three, safe, '/login'), three.url());
} catch (e) {
  is('runs to the end', false, e.message);
}
await waiting;
finish();
