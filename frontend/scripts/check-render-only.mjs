// Next.js only renders (ADR 0001): no Server Functions and no Route Handlers besides
// app/sitemap.ts and app/robots.ts. ESLint flags these too; this check also sees files ESLint
// ignores or never reaches. Run by `just check` through `pnpm check:render-only`.
import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";

const root = new URL("..", import.meta.url).pathname;
const skipped = new Set(["node_modules", ".next", "cache", ".git"]);
const code = /\.[cm]?[jt]sx?$/;
// Code files that Next turns into a route answered by a handler.
const routeFile = /^route\.[cm]?[jt]sx?$/;
const metadataRouteFile =
  /^(sitemap|robots|manifest|icon|apple-icon|opengraph-image|twitter-image)\d*\.[cm]?[jt]sx?$/;
const allowed = new Set(["app/sitemap.ts", "app/robots.ts"]);
const useServer = /^\s*["']use server["']/m;

function* walk(directory) {
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    if (skipped.has(entry.name)) continue;
    const path = join(directory, entry.name);
    if (entry.isDirectory()) yield* walk(path);
    else if (code.test(entry.name)) yield path;
  }
}

const violations = [];
for (const path of walk(root)) {
  const file = relative(root, path);
  const segments = file.split("/");
  const name = segments.at(-1);
  if (allowed.has(file)) continue;
  if (routeFile.test(name)) {
    violations.push(
      `${file}: Route Handlers are not used; call the Rust API instead`,
    );
  } else if (segments.includes("app") && metadataRouteFile.test(name)) {
    violations.push(
      `${file}: only app/sitemap.ts and app/robots.ts may generate a route; use a static file`,
    );
  } else if (segments[0] === "pages" && segments[1] === "api") {
    violations.push(
      `${file}: API Routes are not used; call the Rust API instead`,
    );
  }
  if (useServer.test(readFileSync(path, "utf8"))) {
    violations.push(`${file}: Server Functions ("use server") are not used`);
  }
}

if (violations.length > 0) {
  console.error("Next.js only renders (ADR 0001):");
  for (const violation of violations) console.error(`  ${violation}`);
  process.exit(1);
}
console.log(
  "No Route Handlers or Server Functions besides sitemap.ts and robots.ts.",
);
