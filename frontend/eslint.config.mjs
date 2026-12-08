import { defineConfig, globalIgnores } from "eslint/config";
import nextVitals from "eslint-config-next/core-web-vitals";
import nextTs from "eslint-config-next/typescript";
import prettier from "eslint-config-prettier/flat";

const useAnApiModule =
  "Call the API through a named function in the feature's API module, lib/api/<feature>.ts, instead.";

// `regex` is matched against the import path as written, so each boundary covers the `@/`
// alias and the relative spellings.
const rawApiClient = {
  regex: "(^|/)api/client(\\.[cm]?[jt]sx?)?$",
  message: useAnApiModule,
};
const appFromComponents = {
  regex: "^@/app(/|$)|^(\\.{1,2}/)+app(/|$)",
  message:
    "components/ holds UI shared across routes and never imports from app/; move what it needs into components/ or lib/.",
};

export default defineConfig([
  ...nextVitals,
  ...nextTs,
  prettier,
  {
    rules: {
      // Next.js only renders; all logic lives in the Rust API (ADR 0001, ADR 0006).
      "no-restricted-syntax": [
        "error",
        {
          selector: "ExpressionStatement[directive='use server']",
          message:
            "Server Functions are not used; call the Rust API instead (ADR 0001).",
        },
      ],
      // No bare fetch: every API call is a named function in an API module, built on the typed
      // client in lib/api/client.ts, so contract drift is a type error instead of a runtime bug.
      "no-restricted-globals": [
        "error",
        {
          name: "fetch",
          message: useAnApiModule,
        },
      ],
      "no-restricted-properties": [
        "error",
        ...["globalThis", "window", "self"].map((object) => ({
          object,
          property: "fetch",
          message: useAnApiModule,
        })),
      ],
      // Pages and components never talk HTTP: only the per-feature API modules in lib/api/
      // import the raw client.
      "no-restricted-imports": ["error", { patterns: [rawApiClient] }],
    },
  },
  {
    // The API modules are the one place that imports the raw client. Off, not narrowed, while
    // the raw client is the base block's only pattern; list the others here if it gains one.
    files: ["lib/api/**"],
    rules: { "no-restricted-imports": "off" },
  },
  {
    // A later block replaces the rule's options, so this one repeats the raw client boundary.
    files: ["components/**"],
    rules: {
      "no-restricted-imports": [
        "error",
        { patterns: [rawApiClient, appFromComponents] },
      ],
    },
  },
  {
    // Route Handlers, and metadata routes generated from code, are Route Handlers too. Only
    // app/sitemap.ts and app/robots.ts may exist; `pnpm check:render-only` asserts the same.
    files: [
      "**/route.{js,jsx,ts,tsx,mjs,mts,cjs,cts}",
      "**/{manifest,icon,apple-icon,opengraph-image,twitter-image}*.{js,jsx,ts,tsx,mjs,mts,cjs,cts}",
      "**/{sitemap,robots}*.{js,jsx,ts,tsx,mjs,mts,cjs,cts}",
      "pages/api/**",
    ],
    ignores: ["app/sitemap.ts", "app/robots.ts"],
    rules: {
      "no-restricted-syntax": [
        "error",
        {
          selector: "Program",
          message:
            "Route Handlers are not used besides app/sitemap.ts and app/robots.ts; call the Rust API instead (ADR 0001).",
        },
      ],
    },
  },
  globalIgnores([".next/**", "next-env.d.ts", "lib/api-types.ts"]),
]);
