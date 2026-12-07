# Research: SSR frontend frameworks compared

Ticket: [#3](https://github.com/redplanettribe/problem_repo/issues/3).
Parent map: [#1](https://github.com/redplanettribe/problem_repo/issues/1).
Researched on 2026-12-07 against primary sources (official docs, release notes, GitHub repos, npm registry).
Every claim below links to its source.
Items I could not verify are collected in [Unverified or open](#unverified-or-open).

## Question

Which SSR frontend frameworks are viable for this project, and how do they compare on SEO for user-generated **Problem** and **Solution** pages, fit with a separate Rust REST backend, running as a self-hosted Node process in one container next to the Rust binary, PWA and Spanish-first i18n, and contributor accessibility and long-term stability?

Candidates: Next.js (App Router), SvelteKit, Astro (SSR mode), React Router (framework mode), TanStack Start.

## Current versions (as of 2026-12-07)

| Framework | Latest stable | Last major | Minimum Node | License |
| --- | --- | --- | --- | --- |
| Next.js | 16.5.1 (npm), 16.5.0 [release](https://github.com/vercel/next.js/releases/tag/v16.5.0) | 16.0 on 2025-10-21 ([blog](https://nextjs.org/blog/next-16)) | >=20.9.0 ([npm](https://www.npmjs.com/package/next)) | MIT ([repo](https://github.com/vercel/next.js)) |
| SvelteKit | 3.5.0 ([release](https://github.com/sveltejs/kit/releases/tag/%40sveltejs%2Fkit%403.5.0)), Svelte 5.60.2 | 3.0 on 2026-10-01 ([release](https://github.com/sveltejs/kit/releases/tag/%40sveltejs/kit%403.0.0), [blog](https://svelte.dev/blog/sveltekit-3-is-here)) | >=22.17 ([npm](https://www.npmjs.com/package/@sveltejs/kit)) | MIT ([repo](https://github.com/sveltejs/kit)) |
| Astro | 7.4.14, `@astrojs/node` 11.1.15 ([releases](https://github.com/withastro/astro/releases)) | 7.0 on 2026-06-22 ([blog](https://astro.build/blog/astro-7/)) | >=22.23.4 per npm `engines` ([npm](https://www.npmjs.com/package/astro)) | MIT ([LICENSE](https://github.com/withastro/astro/blob/main/LICENSE)) |
| React Router | 8.5.3; 7.18.7 still patched ([releases](https://github.com/remix-run/react-router/releases)) | 8.0 on 2026-06-17 ([changelog](https://github.com/remix-run/react-router/blob/main/CHANGELOG.md#v800)) | >=22.22.0 ([changelog](https://github.com/remix-run/react-router/blob/main/CHANGELOG.md#v800)) | MIT ([repo](https://github.com/remix-run/react-router)) |
| TanStack Start | `@tanstack/react-start` 1.170.1 ([npm](https://www.npmjs.com/package/@tanstack/react-start)) | 1.0 declared stable on 2026-10-13 ([blog](https://tanstack.com/blog/tanstack-start-1-0)) | >=22.12.0 ([npm](https://www.npmjs.com/package/@tanstack/react-start)) | MIT ([repo](https://github.com/TanStack/router)) |

Version numbers and `engines` fields were read with `npm view <pkg> version engines` on 2026-12-07.

## Findings per framework

### Next.js 16 (App Router)

**SEO.**
`generateMetadata` produces per-page metadata from async data, including Open Graph, robots and canonical fields ([docs](https://nextjs.org/docs/app/api-reference/functions/generate-metadata)).
By default metadata can be streamed and appended to `<body>` after the initial UI; Next.js says this is verified to work for JS-executing bots like Googlebot, and for "HTML-limited bots" (e.g. `facebookexternalhit`) it waits and puts tags in `<head>` ([docs, Streaming metadata](https://nextjs.org/docs/app/api-reference/functions/generate-metadata#streaming-metadata)).
Setting `htmlLimitedBots: /.*/` disables streaming metadata entirely ([same section](https://nextjs.org/docs/app/api-reference/functions/generate-metadata#streaming-metadata)).
Manifest and sitemap are file conventions in the App Router ([manifest docs](https://nextjs.org/docs/app/api-reference/file-conventions/metadata/manifest)).
`app/sitemap.ts` can query data at request time, and `generateSitemaps` splits large sitemaps into multiple files ([sitemap docs](https://nextjs.org/docs/app/api-reference/file-conventions/metadata/sitemap)).
Caching and ISR use a server cache that lives on local disk plus 50 MB in memory by default, and "works automatically for a single self-hosted `next start` instance with persistent local disk" ([self-hosting guide](https://nextjs.org/docs/app/guides/self-hosting#caching-and-isr)).
On ephemeral disks or multiple instances you need a custom `cacheHandler` (e.g. Redis) ([same guide](https://nextjs.org/docs/app/guides/self-hosting#configuring-caching)).

**Rust REST backend fit and lock-in.**
Server Components can fetch from any HTTP API, so no BFF layer is required; Server Functions (Server Actions) are an optional Next-specific feature whose closures Next.js encrypts per build ([self-hosting guide](https://nextjs.org/docs/app/guides/self-hosting#server-functions-encryption-key)).
Next.js 16.2 (2026-03-25) shipped a stable, versioned Adapter API that Vercel's own adapter also uses, with a public test suite ([blog](https://nextjs.org/blog/nextjs-across-platforms)).
The same post says "Many Next.js apps are deployed as a single Node.js server running `next start`... without limitations" ([blog](https://nextjs.org/blog/nextjs-across-platforms)).

**Self-hosted Node in one container.**
`output: 'standalone'` traces dependencies into `.next/standalone` with a minimal `server.js`, so `node_modules` does not need installing; `public` and `.next/static` must be copied in manually ([output docs](https://nextjs.org/docs/app/api-reference/config/next-config-js/output)).
`PORT` and `HOSTNAME` env vars control binding ([same page](https://nextjs.org/docs/app/api-reference/config/next-config-js/output#running-standalone-output)).
Next.js recommends a reverse proxy in front of the server ([self-hosting guide](https://nextjs.org/docs/app/guides/self-hosting#reverse-proxy)).
Image optimization works with `next start` but may need memory-allocator configuration on glibc Linux to avoid excessive memory use ([same guide](https://nextjs.org/docs/app/guides/self-hosting#image-optimization)).
Graceful shutdown on `SIGTERM`/`SIGINT` is supported ([same guide](https://nextjs.org/docs/app/guides/self-hosting#after)).

**PWA and i18n.**
Built-in manifest convention; service workers are hand-written, and for offline caching the docs point to the third-party Serwist ([PWA guide](https://nextjs.org/docs/app/guides/progressive-web-apps)).
App Router has no built-in i18n; the guide shows `app/[lang]` routing via Proxy plus dictionaries, and lists libraries such as `next-intl`, Paraglide and Lingui ([i18n guide](https://nextjs.org/docs/app/guides/internationalization)).

**Community and stability.**
Largest ecosystem: about 144k GitHub stars ([repo](https://github.com/vercel/next.js)) and about 93M npm downloads in the week ending 2026-12-06 ([npm API](https://api.npmjs.org/downloads/point/last-week/next)).
Since July 2026 Next.js runs a formal, roughly monthly security release program, motivated by rising AI-assisted vulnerability discovery ([blog](https://nextjs.org/blog/next-security-release-program)).
The blog lists scheduled or out-of-band security releases in July, August, September (two), October, November and December 2026 ([blog index](https://nextjs.org/blog)).
In December 2025 a critical RSC protocol vulnerability (CVE-2025-66478) required urgent upgrades ([advisory](https://nextjs.org/blog/CVE-2025-66478)).
Practical consequence: a self-hosted Next.js app must be upgraded promptly and often.

### SvelteKit 3

**SEO.**
SSR is the default and the docs state "server-side rendered content is indexed more frequently and reliably" ([SEO docs](https://svelte.dev/docs/kit/seo)).
Per-page title and meta go in `<svelte:head>`, typically fed by `load` data, and sitemaps are a dynamic endpoint you write ([SEO docs](https://svelte.dev/docs/kit/seo)).
Output caching is via HTTP headers: `setHeaders` in `load` sets `cache-control` on the SSR'd HTML ([load docs](https://svelte.dev/docs/kit/load)).
I found no built-in server-side output cache for adapter-node (see unverified list).

**Rust REST backend fit and lock-in.**
`load` functions call any API with `event.fetch`; the docs note universal `load` can call an external API directly from the browser when no private credentials are needed, while server `load` is for private data ([load docs](https://svelte.dev/docs/kit/load)).
Deployment goes through adapters; `adapter-node` is first-party ([adapter-node docs](https://svelte.dev/docs/kit/adapter-node)).

**Self-hosted Node in one container.**
`adapter-node` writes `build/` and runs with `node build`; it listens on `0.0.0.0:3000` by default and honors `PORT`, `HOST`, `ORIGIN`, `BODY_SIZE_LIMIT` and `SHUTDOWN_TIMEOUT` ([adapter-node docs](https://svelte.dev/docs/kit/adapter-node)).
Unlike Next standalone, it needs `package.json` plus production `node_modules` (`npm ci --omit dev`) at runtime; dev dependencies are bundled ([adapter-node docs](https://svelte.dev/docs/kit/adapter-node)).
It shuts down gracefully on `SIGTERM`/`SIGINT` ([adapter-node docs](https://svelte.dev/docs/kit/adapter-node)).
A new internal package, `@sveltejs/adapter-server`, provides shared building blocks for standalone-server adapters such as adapter-node and adapter-bun ([README](https://github.com/sveltejs/kit/tree/main/packages/adapter-server)).

**PWA and i18n.**
A `src/service-worker/index.ts` file is bundled and registered automatically; the docs also point to the Vite PWA plugin for Workbox users ([service worker docs](https://svelte.dev/docs/kit/service-workers)).
Vite PWA lists an official SvelteKit integration ([vite-pwa frameworks](https://vite-pwa-org.netlify.app/frameworks/)).
`npx sv add paraglide` scaffolds Paraglide i18n with `reroute`/`handle` hooks and `lang` attributes ([sv CLI docs](https://svelte.dev/docs/cli/paraglide)).

**Community and stability.**
About 21k GitHub stars for `sveltejs/kit` ([repo](https://github.com/sveltejs/kit)) and about 5.2M weekly npm downloads ([npm API](https://api.npmjs.org/downloads/point/last-week/@sveltejs/kit)).
SvelteKit 3 shipped 2026-10-01 with a long list of breaking changes, including Node 22 minimum, removal of `$app/stores`, and `$lib` renamed to `#lib` ([release notes](https://github.com/sveltejs/kit/releases/tag/%40sveltejs/kit%403.0.0)).
An automated migration exists: `npx sv migrate sveltekit-3` ([blog](https://svelte.dev/blog/sveltekit-3-is-here)).
Remote functions, the new type-safe client-server API, are still not stable and require an experimental flag ([blog](https://svelte.dev/blog/sveltekit-3-is-here)).
Risk to note: a new major landed two months ago, so third-party tutorials and AI assistants will often show SvelteKit 2 patterns.

### Astro 7 (on-demand rendering)

**SEO.**
Astro prerenders by default; on-demand rendering is opted into per page with `export const prerender = false`, or globally with `output: 'server'` ([on-demand rendering docs](https://docs.astro.build/en/guides/on-demand-rendering/)).
Astro renders components to HTML with no client-side runtime by default, and interactive islands can use React, Preact, Svelte, Vue or SolidJS ([islands docs](https://docs.astro.build/en/concepts/islands/)).
Route caching became stable in Astro 7 with a platform-agnostic `Astro.cache` API supporting `maxAge`, `swr`, tags, and tag or path invalidation ([Astro 7 blog](https://astro.build/blog/astro-7/), [caching guide](https://docs.astro.build/en/guides/caching/)).
The caching guide's Node example uses an in-memory provider, `memoryCache()`, with `@astrojs/node` standalone ([caching guide](https://docs.astro.build/en/guides/caching/)).
`@astrojs/sitemap` only covers static routes and "cannot generate sitemap entries for dynamic routes in SSR mode", so a hand-written sitemap endpoint is needed for UGC pages ([sitemap docs](https://docs.astro.build/en/guides/integrations-guide/sitemap/)).

**Rust REST backend fit and lock-in.**
Server-side frontmatter can fetch any API, and the response can be controlled with `Astro.response.headers` ([on-demand rendering docs](https://docs.astro.build/en/guides/on-demand-rendering/)).
The Astro company joined Cloudflare on 2026-01-16; the announcement says Astro "stays open-source and MIT-licensed", keeps open governance, and "continues to support a wide set of deployment targets, not just Cloudflare" ([Astro blog](https://astro.build/blog/joining-cloudflare/)).

**Self-hosted Node in one container.**
`@astrojs/node` standalone mode builds a server that starts with `node ./dist/server/entry.mjs`, serves `dist/client` itself, and honors `HOST`/`PORT` ([Node adapter docs](https://docs.astro.build/en/guides/integrations-guide/node/)).
Sessions default to the local filesystem driver; `session: false` drops it if unused ([Node adapter docs](https://docs.astro.build/en/guides/integrations-guide/node/)).

**PWA and i18n.**
Vite PWA lists an official Astro integration ([vite-pwa frameworks](https://vite-pwa-org.netlify.app/frameworks/)).
Built-in i18n handles routing only (`locales`, `defaultLocale`, `prefixDefaultLocale`, `fallback`), not UI string translation ([i18n docs](https://docs.astro.build/en/guides/internationalization/)).

**Community and stability.**
About 65k GitHub stars ([repo](https://github.com/withastro/astro)) and about 13.5M weekly npm downloads ([npm API](https://api.npmjs.org/downloads/point/last-week/astro)).
Astro is the only candidate with official Spanish documentation ([docs.astro.build/es](https://docs.astro.build/es/getting-started/)).
Astro 7 introduced breaking changes in the new Rust compiler, which now errors on unclosed tags instead of auto-correcting ([Astro 7 blog](https://astro.build/blog/astro-7/)).
Fit caveat: Astro's model is content-first with islands; highly interactive views (forms, live collaboration, a future whiteboard) are built as islands in another UI framework, so contributors effectively learn Astro plus that framework.

### React Router 8 (framework mode)

**SEO.**
Framework mode server-renders by default (`ssr: true`) and can prerender selected URLs ([pre-rendering docs](https://reactrouter.com/how-to/pre-rendering), [rendering docs](https://reactrouter.com/start/framework/rendering)).
Per-route `loader` runs on the server and `meta`/`headers` exports control tags and `Cache-Control`; since React 19 the docs recommend rendering `<title>` and `<meta>` directly in components ([route module docs](https://reactrouter.com/start/framework/route-module)).
There is no built-in ISR or server output cache; caching is via HTTP headers ([rendering docs](https://reactrouter.com/start/framework/rendering), [route module docs](https://reactrouter.com/start/framework/route-module)).

**Rust REST backend fit and lock-in.**
Loaders are plain async functions that can fetch any API; official templates include plain Node with Docker and a custom Express server, deployable to any Docker host ([deploying docs](https://reactrouter.com/start/framework/deploying)).

**Self-hosted Node in one container.**
`@react-router/serve` is "a production-ready but basic Node.js server" built on Express, run as `react-router-serve <server-build-path>` with `PORT`/`HOST` ([serve docs](https://reactrouter.com/api/other-api/serve)).
For customization the docs recommend owning the server via `@react-router/express` ([serve docs](https://reactrouter.com/api/other-api/serve)).

**PWA and i18n.**
No built-in PWA or i18n support found in the docs.
Vite PWA lists a Remix integration but not React Router 8 specifically ([vite-pwa frameworks](https://vite-pwa-org.netlify.app/frameworks/)); whether it works with v8 is unverified.

**Community and stability.**
About 57k GitHub stars ([repo](https://github.com/remix-run/react-router)) and about 4.9M weekly downloads of `@react-router/dev` ([npm API](https://api.npmjs.org/downloads/point/last-week/@react-router/dev)).
v8 (2026-06-17) is the first release under an open governance model and a planned yearly major cadence aligned with Node LTS EOL, with v9 expected around mid 2027 ([changelog](https://github.com/remix-run/react-router/blob/main/CHANGELOG.md#v800)).
Breaking changes are introduced ahead of time behind future flags, so majors are meant to be "relatively boring" ([changelog](https://github.com/remix-run/react-router/blob/main/CHANGELOG.md#v800)).

### TanStack Start 1.x

**SEO.**
Full-document SSR and streaming are core features ([overview](https://tanstack.com/start/latest/docs/framework/react/overview)).
A per-route `head()` built from `loader` data produces titles, Open Graph, canonical and JSON-LD; sitemaps can be generated at build time, served statically, or produced by a dynamic server route ([SEO guide](https://tanstack.com/start/latest/docs/framework/react/guide/seo)).
ISR-style caching relies on standard `Cache-Control` headers and a CDN; the guide does not cover self-hosted caching without a CDN ([ISR guide](https://tanstack.com/start/latest/docs/framework/react/guide/isr)).

**Rust REST backend fit and lock-in.**
Server functions are type-safe RPCs, but are optional; loaders can call any API ([overview](https://tanstack.com/start/latest/docs/framework/react/overview)).
Deployment relies on Vite plus Nitro rather than framework-specific adapters ([1.0 blog](https://tanstack.com/blog/tanstack-start-1-0), [hosting guide](https://tanstack.com/start/latest/docs/framework/react/guide/hosting)).

**Self-hosted Node in one container.**
With Vite, add the `nitro/vite` plugin and run `node .output/server/index.mjs`; with Rsbuild, serve `dist/client` statically and route other requests to the fetch handler in `dist/server` ([hosting guide](https://tanstack.com/start/latest/docs/framework/react/guide/hosting)).

**PWA and i18n.**
No built-in PWA support found, and Vite PWA does not list TanStack Start ([vite-pwa frameworks](https://vite-pwa-org.netlify.app/frameworks/)).
The Router docs include a detailed i18n guide: optional locale path params, URL `rewrite`, and Paraglide, Intlayer or use-intl integration, including a server-side pattern for Start ([i18n guide](https://tanstack.com/router/latest/docs/framework/react/guide/internationalization-i18n)).

**Community and stability.**
Declared stable at 1.0 on 2026-10-13, with a "formal commitment to the APIs", but no explicit semver policy stated in the post ([1.0 blog](https://tanstack.com/blog/tanstack-start-1-0)).
About 15.5k stars on the shared `TanStack/router` repo ([repo](https://github.com/TanStack/router)) and about 18M weekly npm downloads of `@tanstack/react-start` ([npm API](https://api.npmjs.org/downloads/point/last-week/@tanstack/react-start)).
That download figure looks high relative to the other signals and may be inflated by CI or tooling installs; treat it with caution.
A security advisory (CVE-2026-102989) was published on 2026-09-30 ([blog](https://tanstack.com/blog/tanstack-start-security-update-cve-2026-102989)).
It is the youngest option: stable for less than two months, with the smallest body of production experience to learn from.

## Comparison table

| Criterion | Next.js 16 | SvelteKit 3 | Astro 7 | React Router 8 | TanStack Start 1 |
| --- | --- | --- | --- | --- | --- |
| SSR of dynamic UGC pages | Yes, default for dynamic routes | Yes, default | Yes, opt-in per page or `output: 'server'` | Yes, default | Yes, default |
| Per-page meta / OG from data | `generateMetadata`; streamed to body except for HTML-limited bots | `<svelte:head>` from `load` | Frontmatter + `<head>` | `meta` export or React 19 `<meta>` | `head()` from `loader` |
| Sitemap for UGC | File convention (`sitemap.ts`) | Hand-written endpoint | Hand-written endpoint (`@astrojs/sitemap` is static only) | Hand-written resource route | Dynamic server route or build-time crawl |
| SSR output caching on single Node | Built-in ISR / Cache Components, disk + memory | HTTP headers only | Built-in `Astro.cache` with memory provider | HTTP headers only | HTTP headers / CDN |
| Node runtime artifact | `standalone` `server.js`, no `node_modules` install | `node build` + prod `node_modules` | `node dist/server/entry.mjs` | `react-router-serve` or own Express | Nitro `.output/server/index.mjs` |
| Host lock-in risk | Low for single `next start`; stable Adapter API since 16.2 | Low | Low; owned by Cloudflare, MIT, platform-agnostic pledge | Low | Low (Nitro) |
| PWA | Manifest built-in; SW manual or Serwist | Built-in SW registration; Vite PWA integration | Vite PWA integration | No official integration found | No official integration found |
| i18n | Library (next-intl, Paraglide, ...) | `sv add paraglide` | Routing built-in; strings via library | Library | Detailed docs; Paraglide etc. |
| UI paradigm to learn | React + RSC + caching model | Svelte 5 | Astro + an island framework | React | React + TanStack Router |
| Official Spanish docs | Not found | Not found | Yes | Not found | Not found |
| GitHub stars (repo) | ~144k | ~21k | ~65k | ~57k | ~15.5k (shared repo) |
| Weekly npm downloads | ~93M | ~5.2M | ~13.5M | ~4.9M (`@react-router/dev`) | ~18M (suspect) |
| Stability signal | Mature; monthly security releases | Major 3.0 two months old | Major 7.0 six months old; Cloudflare-backed | Yearly majors, future flags, open governance | 1.0 two months old |

## Unverified or open

- **Memory footprint and cold start.**
  None of the official sources publish RSS or startup numbers for a self-hosted Node server, so I could not compare them from primary sources.
  I did not benchmark locally because the local Node (22.14) is below the minimums of SvelteKit 3, Astro 7 and React Router 8.
  This matters for a single shared Sevalla container, so a short prototype ticket measuring idle RSS, RSS under light load, and time-to-first-response for each shortlisted starter is recommended.
- **Built-in SSR output cache in SvelteKit adapter-node.**
  I found only `setHeaders`-based caching in the docs; I did not find an ISR-like cache for adapter-node, but did not read every page.
- **Spanish documentation.**
  I confirmed official Spanish docs only for Astro.
  For the others I found no official Spanish translation, but did not exhaustively search community translations.
- **Vite PWA with React Router 8 and TanStack Start.**
  Not listed as official integrations; compatibility not tested.
- **TanStack Start download numbers.**
  The npm figure is reported as-is from the npm API and may not reflect real adoption.
- **Astro `engines` value `>=22.23.4`.**
  Read from npm metadata; I did not cross-check it against Node's release list.

## Implications for this project

This section does not make the choice; that belongs to the later grilling ticket.

- All five candidates can server-render dynamic **Problem** and **Solution** pages with per-page meta, run as a plain Node process in a container, and call a separate Rust REST API without a BFF.
  None of them forces Vercel.
- With one Node process next to a Rust binary, simplicity of the runtime artifact and memory use matter more than edge or CDN features.
  Next.js `standalone` gives the cleanest artifact, but brings the largest feature surface (RSC, Server Actions, caching model) and a monthly security-patch cadence the maintainer must keep up with alone.
- Strongest-looking options, and why:
  - **SvelteKit**: first-party `adapter-node`, built-in service worker support plus Vite PWA, one-command Paraglide i18n, small runtime, and a simple mental model for newcomers.
    Main risk is that SvelteKit 3 is new, so examples and AI-assisted contributions will often show outdated v2 patterns.
  - **React Router 8**: plain React with a small server surface, loaders that map naturally onto a REST backend, and the most predictable release policy (future flags, yearly majors, open governance).
    React is the most widely known UI library, which helps an OSS community.
    Gaps are PWA and i18n, which need third-party libraries.
  - **Astro 7** is strong if the site stays mostly read-heavy content, with built-in route caching and official Spanish docs; it is weaker if the product grows into highly interactive collaboration UI, since that lives in islands of another framework.
- **Next.js** remains viable and has the biggest hiring and tutorial pool, but its complexity and security cadence weigh against it for a solo-maintained, self-hosted project.
- **TanStack Start** has strong SEO and i18n docs but is the youngest stable option and lacks a PWA story, so it carries more long-term risk today.
- Before the grilling ticket, a small prototype that measures memory and startup of the shortlisted starters inside the target container would close the biggest open gap.
