import { NextResponse, type NextRequest } from "next/server";

import { logger } from "@/lib/logger";
import { REQUEST_ID_HEADER, acceptOrGenerateRequestId } from "@/lib/request-id";
import {
  SEARCHED_WORDS_HEADER,
  searchedWordsHeaderValue,
} from "@/lib/searched-words";

// The edge of Node: every request gets its id here, before rendering or the /api rewrite to
// Rust. The id travels on as a request header and is echoed in the response; on /buscar the words
// searched travel on beside it, for the header's search box.
export function proxy(request: NextRequest) {
  const requestId = acceptOrGenerateRequestId(
    request.headers.get(REQUEST_ID_HEADER),
  );
  const headers = new Headers(request.headers);
  headers.set(REQUEST_ID_HEADER, requestId);
  // The header's search box holds the words on /buscar; a client never sets them itself.
  headers.delete(SEARCHED_WORDS_HEADER);
  const searchedWords = searchedWordsHeaderValue(request.nextUrl);
  if (searchedWords) headers.set(SEARCHED_WORDS_HEADER, searchedWords);

  const { pathname } = request.nextUrl;
  // Health probes arrive every few seconds; like Rust, log them only at debug.
  const level = pathname.startsWith("/api/health/") ? "debug" : "info";
  // The path alone, never the query string, for every route, as Rust's request span logs it
  // (platform/telemetry.rs says why).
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
