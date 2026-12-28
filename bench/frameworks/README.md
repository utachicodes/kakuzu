# What JavaScript frameworks ship for a trivial page

Measured on 2026-12-28.

The page is `<h1>Hello</h1>` and one `<p>`. It has no interactivity. Each app is a
production build with the default settings of the official starter.

| Framework | Version | JS files, raw B | JS files, gzip B | Inline JS, raw B | HTML, raw B | node_modules, MB | Packages | Build, s |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| Next.js (App Router) | 16.5.3 | 460,430 | 136,555 | 3,986 | 5,061 | 370.1 | 29 | 1.92 |
| Nuxt | 4.7.1 | 110,885 | 41,529 | 153 | 807 | 196.3 | 453 | 1.97 |
| SvelteKit | 3.7.0 | 83,117 | 32,462 | 530 | 1,747 | 76.8 | 53 | 1.39 |
| React Router (framework mode) | 8.5.5 | 357,689 | 113,577 | 2,568 | 3,250 | 119.2 | 185 | 0.58 |
| Astro | 7.5.3 | 0 | 0 | 0 | 374 | 164.1 | 189 | 0.65 |
| SolidStart | 2.2.6 | 11,880 | 4,604 | 366 | 923 | 99.9 | 167 | 2.05 |
| Angular (SSR) | 22.3.4 | 232,517 | 72,970 | 163 | 900 | 317.2 | 368 | 1.90 |
| Vite + React (SPA) | 19.3.1 | 218,422 | 67,495 | 0 | 460 | 98.6 | 29 | 0.49 |
| Vite + Vue (SPA) | 3.5.48 | 62,693 | 24,181 | 0 | 457 | 83.8 | 54 | 1.00 |

"JS files" is every script file Chrome downloads on the first load of `/`, including
modulepreload. Inline JS is counted separately and is also part of the HTML size.
Vite + React and Vite + Vue show the version of React and Vue. B is bytes. MB is 1024 x 1024 bytes.

Machine: Apple M3 Pro, 11 cores, 18 GiB RAM, darwin 27.0.0 arm64, Node v26.12.1, npm 11.20.0, Chrome/159.0.8154.113.

For the Vite apps, bundling alone took 0.42 s (react) and 0.43 s (vue). The rest is the type check. The machine was shared with other work, so treat build times as rough.

## Servers

The same page, from each framework's own production server. One server runs at a time.

| Framework | Requests a second | p99, ms | Memory after, MB | Start to first page, ms |
|---|---:|---:|---:|---:|
| Kakuzu | 97,840 | < 1 | 2.7 | 653 |
| SvelteKit | 19,052 | 4 | 214.7 | 187 |
| SolidStart | 19,908 | 2 | 192 | 180 |
| Angular SSR | 15,808 | 5 | 206.7 | 214 |
| Astro | 13,252 | 5 | 247.4 | 243 |
| Next.js | 8,766 | 7 | 308.9 | 528 |
| React Router | 4,163 | 32 | 244.5 | 374 |
| Nuxt | 5,789 | 15 | 238.2 | 230 |

- Client: `autocannon` 8.0.0, 2 workers, 32 connections, HTTP/1.1 keep-alive, loopback. 2 s warm-up, then 4 s.
- This is one full run. An earlier run the same day, before Kakuzu could stream, gave Kakuzu 114,576 and most
  others 1 to 18% more than here (React Router 46% more). Streaming cost Kakuzu 11 to 14% in a side by side test.
- macOS checks a new program the first time it starts. That is most of Kakuzu's 653 ms. After that it takes about 14 ms.
- Every server is one process with its default settings. More Node processes would answer more and use more memory.
- Memory is the resident size of the server and its child processes, right after the load.
- Next.js serves this page from its build cache (`x-nextjs-cache: HIT`). We did not check whether the others cache it.
- Astro and SvelteKit are not in their starter setup here: `@astrojs/node` (standalone, `output: "server"`)
  and `@sveltejs/adapter-node` replace the static and automatic defaults, because their preview servers are
  not meant for production. React and Vue single-page apps are left out: any file server can host them.
- Kakuzu is `blood/web/hello`, a release build. It sends six security headers with every answer. The other seven sent none.
- The page does no work. An app that waits on a database will show a much smaller gap.

## With less JavaScript

Four of these frameworks can ship this page with no JavaScript. Astro does it by default.
The others need the change below. The Next.js row and the Nuxt router row
are not opt-outs. They show how much a starter choice matters.

| Framework | Change | JS files, raw B | JS files, gzip B | Inline JS, raw B |
|---|---|---:|---:|---:|
| Next.js (App Router) | next.config.ts without cacheComponents and partialPrefetching | 458,697 | 136,152 | 3,850 |
| Nuxt | features.noScripts: true in nuxt.config.ts | 0 | 0 | 0 |
| Nuxt | page moved to app/pages/index.vue, which turns the router on | 165,792 | 60,824 | 153 |
| SvelteKit | export const csr = false in +page.ts | 0 | 0 | 0 |
| React Router (framework mode) | `<Scripts />` and `<ScrollRestoration />` left out of root.tsx | 0 | 0 | 0 |

With these opt-outs the page loses client-side navigation and hydration for the affected
routes. We found no documented equivalent for Next.js App Router or Angular in the pages we
checked. We did not look for one in SolidStart beyond its config types. That is not proof that
none exists.

## Method

- Apps come from the official starters: create-next-app 16.5.3 (`--empty`, TypeScript, no
  Tailwind, no ESLint), create-nuxt 4.2.0 (minimal), sv 1.12.1 (minimal, TypeScript),
  create-react-router 8.5.5, create-astro 5.3.3 (minimal), create-solid 0.14.0 (SolidStart v2,
  bare), Angular CLI 22.3.2 (`--ssr`, CSS), create-vite 9.4.2 (react-ts, vue-ts).
- We replaced the starter page with the test page. We removed starter logos, welcome
  components, the SvelteKit layout that only sets a favicon, the Nuxt route announcer, the
  Google Fonts links in React Router and the unused `RouterOutlet` in Angular. These removals
  can only lower the numbers.
- The exact sources and lockfiles are in `fixtures/`.
- Each production server or official preview runs on localhost. Headless Chrome opens `/` with
  an empty cache and waits until the network is quiet for 3 seconds. Each page is loaded twice
  and the two loads must agree.
- Sizes are of the decoded files. Each file is then compressed alone with gzip level 9 and the
  results are added. Server compression settings do not affect the numbers. Each file size is
  checked against what Chrome reports.
- The script checks that the page shows the heading and the paragraph, and records script
  errors. There were none.
- `node_modules` is measured with `du -sk` right after `npm ci`, before any build. Packages are
  counted from the lockfile npm writes inside `node_modules`, so optional packages for other
  platforms are not counted.
- Build time is the wall time of `npm run build`. Output and caches are deleted before each
  run. One untimed run comes first, then three timed runs. The table shows the median.
- Telemetry is turned off with each tool's environment variable.

## Caveats

- These numbers are for a trivial page. They show the fixed cost of a framework. They do not
  predict the size of a real app.
- The apps do not all include the same things. Next.js, React Router, SvelteKit and the Angular
  starter include a client router. The Nuxt and SolidStart
  starters used here do not. The table above shows Nuxt with its router on. SolidStart with a
  router was not measured, and would be larger.
- The SolidStart number is small, so we checked it separately. We put the starter's counter
  button back. The page still loaded one script file (13,478 B), and clicking the button updated
  the count. So the page does hydrate.
- The Next.js `--empty` starter turns on `cacheComponents` and `partialPrefetching`. The table
  above shows the result without them.
- Next.js also lists a `nomodule` polyfill file. Chrome does not download it, so it is not counted.
- The two Vite apps are client-rendered. Their HTML has an empty root element and shows nothing
  without JavaScript. All other apps serve the heading in the HTML.
- `npm run build` does different work in each starter. Next.js, Angular and
  both Vite starters also check types. The others do not.
- `node_modules` includes development tools chosen by each starter. Angular includes a test
  runner, jsdom and Prettier. The React starter includes a linter. Size depends on the platform.
- Angular's server rejects unknown host names. We set its `allowedHosts` option to `127.0.0.1`
  so that it answers on localhost. This is server configuration. The script files are unaffected.
- SolidStart 2 uses Solid 1.9 here, because that is what its starter and peer dependency ask for.
  Solid 2 was not measured.
- Astro ships no JavaScript here because the page has no interactive components.
- Inline script sizes can vary by a few bytes between builds, because they contain build ids.

## Run it again

```sh
BENCH_DIR=/tmp/framework-bench node run.mjs
```

This needs Node 26, npm and Chrome. Set `CHROME` to the browser binary if it is not in the
default macOS location. Steps can run alone: `install`, `page`, `time`, `report`. Use
`--only=next,nuxt` to pick frameworks. Results go to `results.json`, which also lists every
script file.

For the servers, build Kakuzu and the two adapter versions first, in `astro-node` and `sveltekit-node`:

```sh
(cd ../../blood/web && blood build hello.main -o /tmp/hello --release)
BENCH_DIR=/tmp/framework-bench KAKUZU_BIN=/tmp/hello node serve.mjs   # needs autocannon
```
