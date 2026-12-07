# ESLint and Prettier for the frontend, not Biome

The frontend is linted with ESLint 10 (flat config, `eslint-config-next` core-web-vitals and typescript) and formatted with Prettier 3, both scoped to `frontend/`.
ADR 0001 bans Server Functions, and ESLint enforces that with one built-in rule: `no-restricted-syntax` with the selector `ExpressionStatement[directive='use server']`.
ESLint also carries every `@next/next` rule and the stable React Compiler rules of `eslint-plugin-react-hooks`.
We accept two tools and slower runs in exchange for enforcing our own architecture rule with a stable, built-in mechanism and full Next.js rule coverage.

## Considered Options

- **Biome 2.6**: one fast tool for lint and format, and `create-next-app` offers it.
  It was rejected because banning `"use server"` needs a GritQL plugin whose syntax node names may change between Biome versions, about ten `@next/next` rules (including `no-html-link-for-pages`) have no equivalent, and its React Compiler rule is still in the nursery.

## Consequences

- Neither tool sees file names, so the ADR 0001 ban on Route Handlers other than `sitemap.ts` and `robots.ts` is a separate `just check` assertion that fails when any other `frontend/app/**/route.*` exists.
- Next.js 16 removed `next lint` and no longer lints during `next build`, so `just check` runs ESLint and the Prettier check explicitly.
- Revisit if Biome ships a stable way to ban directives and closes the Next.js rule gap.
