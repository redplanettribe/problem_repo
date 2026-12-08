import createClient from "openapi-fetch";

import { apiInternalUrl } from "../api-internal-url";
import type { paths } from "../api-types";
import { logger } from "../logger";
import { currentRequestId } from "../request-context";
import { REQUEST_ID_HEADER } from "../request-id";

// The raw client, and the only way the frontend calls the API: typed by `lib/api-types.ts`,
// which `just gen` generates from `backend/openapi.json`, so a contract change is a type error
// in the API modules. Only the per-feature API modules beside this file import it; pages and
// components call their named functions instead (ESLint enforces it).
export const api = createClient<paths>({ baseUrl: apiInternalUrl });

// When each call in flight started. Weak, so a call that never settles leaves nothing behind.
const started = new WeakMap<Request, number>();

function callFields(request: Request) {
  const { pathname, search } = new URL(request.url);
  const start = started.get(request);
  return {
    request_id: request.headers.get(REQUEST_ID_HEADER) ?? undefined,
    method: request.method,
    uri: pathname + search,
    duration_ms:
      start === undefined ? undefined : Math.round(performance.now() - start),
  };
}

// Every call forwards the id of the request being rendered, so Rust logs it too, and leaves one
// line saying how the API answered.
api.use({
  async onRequest({ request }) {
    const requestId = await currentRequestId();
    if (requestId) request.headers.set(REQUEST_ID_HEADER, requestId);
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
