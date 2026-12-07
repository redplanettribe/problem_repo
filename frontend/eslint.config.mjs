import { defineConfig, globalIgnores } from "eslint/config";
import nextVitals from "eslint-config-next/core-web-vitals";
import nextTs from "eslint-config-next/typescript";
import prettier from "eslint-config-prettier/flat";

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
      // Every API call goes through the typed client in lib/api.ts, so contract drift is a
      // type error instead of a runtime bug.
      "no-restricted-globals": [
        "error",
        {
          name: "fetch",
          message:
            "Call the API through the typed client `api` from @/lib/api instead.",
        },
      ],
      "no-restricted-properties": [
        "error",
        ...["globalThis", "window", "self"].map((object) => ({
          object,
          property: "fetch",
          message:
            "Call the API through the typed client `api` from @/lib/api instead.",
        })),
      ],
    },
  },
  globalIgnores([".next/**", "next-env.d.ts", "lib/api-types.ts"]),
]);
