import createClient from "openapi-fetch";

import type { paths } from "./api-types";

// Where server-side code reaches the Rust API. In the production container Rust listens on
// 127.0.0.1:8081 (ADR 0003); compose points it at the `backend` service instead.
export const apiInternalUrl =
  process.env.API_INTERNAL_URL ?? "http://127.0.0.1:8081";

// The only way the frontend calls the API: typed by `lib/api-types.ts`, which `just gen`
// generates from `backend/openapi.json`, so a contract change is a type error here.
export const api = createClient<paths>({ baseUrl: apiInternalUrl });
