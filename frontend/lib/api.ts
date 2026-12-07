import createClient from "openapi-fetch";

import { apiInternalUrl } from "./api-internal-url";
import type { paths } from "./api-types";
import { logger } from "./logger";
import { currentRequestId } from "./request-context";
import { REQUEST_ID_HEADER } from "./request-id";

// The only way the frontend calls the API: typed by `lib/api-types.ts`, which `just gen`
// generates from `backend/openapi.json`, so a contract change is a type error here.
export const api = createClient<paths>({ baseUrl: apiInternalUrl });

// When each call in flight started, by openapi-fetch's per-call id.
const started = new Map<string, number>();

function callFields(request: Request, id: string) {
  const { pathname, search } = new URL(request.url);
  const start = started.get(id);
  started.delete(id);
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
  async onRequest({ request, id }) {
    const requestId = await currentRequestId();
    if (requestId) request.headers.set(REQUEST_ID_HEADER, requestId);
    started.set(id, performance.now());
    return request;
  },
  onResponse({ request, response, id }) {
    logger.info(
      { ...callFields(request, id), status: response.status },
      "API call finished",
    );
  },
  onError({ request, error, id }) {
    logger.error({ ...callFields(request, id), error }, "API call failed");
  },
});
