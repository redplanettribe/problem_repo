import { headers } from "next/headers";

import { REQUEST_ID_HEADER } from "./request-id";

// The id proxy.ts gave the request being rendered, or undefined outside a request (headers()
// throws there), so an API call made outside a render still works, just without an id.
export async function currentRequestId(): Promise<string | undefined> {
  try {
    return (await headers()).get(REQUEST_ID_HEADER) ?? undefined;
  } catch {
    return undefined;
  }
}
