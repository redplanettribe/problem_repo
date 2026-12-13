import createClient from "openapi-fetch";

import { apiInternalUrl } from "../api-internal-url";
import type { paths } from "../api-types";
import { logger } from "../logger";
import { apiCookieHeader, currentRequestId } from "../request-context";
import { REQUEST_ID_HEADER } from "../request-id";

// The raw client under every API call the frontend makes: typed by `lib/api-types.ts`, which
// `just gen` generates from `backend/openapi.json`, so a contract change is a type error in
// the API modules. Only the per-feature API modules beside this file import it; pages and
// components call their named functions instead (ESLint enforces it).
export const api = createClient<paths>({ baseUrl: apiInternalUrl });

// When each call in flight started. Weak, so a call that never settles leaves nothing behind.
const started = new WeakMap<Request, number>();

function callFields(request: Request) {
  // The path alone, never the query string, as proxy.ts logs a request: a search's words travel
  // in the query string of its call to the API.
  const { pathname } = new URL(request.url);
  const start = started.get(request);
  return {
    request_id: request.headers.get(REQUEST_ID_HEADER) ?? undefined,
    method: request.method,
    uri: pathname,
    duration_ms:
      start === undefined ? undefined : Math.round(performance.now() - start),
  };
}

// Every call forwards the id of the request being rendered, so Rust logs it too, and the
// cookies the API reads, so Rust knows which Member is asking; it leaves one line saying how the
// API answered. Nothing here handles a `Set-Cookie`: only the browser's own requests to /api
// set or clear a cookie (ADR 0011).
api.use({
  async onRequest({ request }) {
    const [requestId, cookie] = await Promise.all([
      currentRequestId(),
      apiCookieHeader(),
    ]);
    if (requestId) request.headers.set(REQUEST_ID_HEADER, requestId);
    if (cookie) request.headers.set("cookie", cookie);
    started.set(request, performance.now());
    return request;
  },
  onResponse({ request, response }) {
    logger.info(
      { ...callFields(request), status: response.status },
      "API call finished",
    );
  },
  onError({ request, error }) {
    logger.error({ ...callFields(request), error }, "API call failed");
  },
});
