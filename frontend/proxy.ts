import { NextResponse, type NextRequest } from "next/server";

import { logger } from "@/lib/logger";
import { REQUEST_ID_HEADER, acceptOrGenerateRequestId } from "@/lib/request-id";

// The edge of Node: every request gets its id here, before rendering or the /api rewrite to
// Rust. The id travels on as a request header and is echoed in the response.
export function proxy(request: NextRequest) {
  const requestId = acceptOrGenerateRequestId(
    request.headers.get(REQUEST_ID_HEADER),
  );
  const headers = new Headers(request.headers);
  headers.set(REQUEST_ID_HEADER, requestId);

  const { pathname } = request.nextUrl;
  // Health probes arrive every few seconds; like Rust, log them only at debug.
  const level = pathname.startsWith("/api/health/") ? "debug" : "info";
  // The path alone, never the query string, for every route: a search carries the words searched
  // in it, and they are stored in no log line (spec #268). A rule with no exception cannot be
  // forgotten by the next route.
  logger[level](
    { request_id: requestId, method: request.method, uri: pathname },
    "request received",
  );

  const response = NextResponse.next({ request: { headers } });
  response.headers.set(REQUEST_ID_HEADER, requestId);
  return response;
}

// Everything but Next's static assets and the favicon.
export const config = {
  matcher: ["/((?!_next/static|_next/image|icon.svg).*)"],
};
