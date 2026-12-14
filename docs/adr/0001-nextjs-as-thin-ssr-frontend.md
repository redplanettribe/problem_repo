# Next.js as a thin SSR layer over the Rust API

The frontend is Next.js (App Router), self-hosted as a `standalone` Node server, chosen over React Router 8 and SvelteKit 3 for its ecosystem size, its familiarity to contributors, and its built-in SEO conventions (`generateMetadata`, `sitemap.ts`, `robots.ts`).
Because the separate Rust REST API owns all data and business logic, Next.js is restricted to rendering: Server Components fetch from the Rust API, Client Components call the Rust API directly at same-origin `/api`, and Server Functions (`"use server"`) and Route Handlers (other than `sitemap.ts` and `robots.ts`) are not used.
This keeps one home for business logic, shrinks the attack surface of the RSC/Server Function protocol, and keeps a later split of frontend and backend cheap.

## Considered Options

- **React Router 8**: plain React, loaders that map onto REST, and the most predictable release policy; it was the research favourite but lost on ecosystem and built-in SEO conventions.
- **SvelteKit 3**: simplest model with first-party PWA and i18n, but its 3.0 major shipped in October 2026, so examples and AI assistants often show outdated patterns, and its contributor pool is smaller.
- **Astro 7**: ruled out because the product will be an interactive app, not a read-heavy catalogue, and interactive views would be islands of a second framework.
- **TanStack Start**: ruled out as too young (1.0 in October 2026) and without a PWA story.

## Consequences

- Next.js runs a roughly monthly security release program, so `next`, `react` and `react-dom` patches are taken automatically: Renovate opens the PRs and they auto-merge on green CI, and `next` is excluded from pnpm's `minimumReleaseAge`.
- Pages render dynamically on every request, with no `"use cache"` or ISR, so new **Problems** and **Solutions** appear immediately; caching is added only when traffic justifies it.
- `htmlLimitedBots: /.*/` puts metadata in `<head>` for every crawler instead of streaming it into `<body>`.
- `images.unoptimized: true` until user images exist, to keep sharp's memory use off the 1 GB instance shared with the Rust binary.
  Amended 2026-12-14: it stays now that **Members** upload **Images** and an **Avatar** ([spec #281](https://github.com/redplanettribe/problem_repo/issues/281), [ADR 0024](0024-images-are-served-by-the-api-from-a-private-bucket-and-only-a-cleaned-copy-is-kept.md)).
  The Rust API resizes each picture once, when it is uploaded, to the sizes the pages show (1600 and 400 px for an **Image**, a 256 px square for an **Avatar**), and serves them itself; the pages use plain `<img>` tags with the stored width and height, pointing at the API's routes.
  The optimiser would decode and resize again in Node, within the same 1 GB, for every width a browser asks for; it would fetch the picture without the visitor's cookies, so the poster of a **Hidden** **Problem** would not see its **Images**; and it keeps copies of its own, which a hidden or erased picture must not have.
  The browser fetches each picture from the API itself, through the `/api` rewrite, so hiding and erasing take effect on its next request.
  An upload is a plain multipart form POST to the Rust API, with no client JavaScript, Route Handler or Server Function.
