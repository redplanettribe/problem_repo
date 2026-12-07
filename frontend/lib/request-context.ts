import { headers } from "next/headers";

import { logger } from "./logger";
import { REQUEST_ID_HEADER } from "./request-id";

// The id proxy.ts gave the request being rendered. Server-side only, inside a request.
export async function currentRequestId(): Promise<string | undefined> {
  return (await headers()).get(REQUEST_ID_HEADER) ?? undefined;
}

// A logger whose lines carry the request id of the request being rendered.
export async function requestLogger() {
  return logger.child({ request_id: await currentRequestId() });
}
