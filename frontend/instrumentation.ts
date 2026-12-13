import type { Instrumentation } from "next";

import { REQUEST_ID_HEADER } from "@/lib/request-id";
import { siteUrl } from "@/lib/site-url";

// Runs once when the server starts: in production it refuses to start without a valid
// `SITE_URL` (domain decision #26) instead of serving pages with wrong canonical URLs, and
// every server refuses an unknown LOG_FORMAT. In JSON, console output becomes JSON lines.
export async function register() {
  if (process.env.NEXT_RUNTIME === "nodejs") {
    try {
      siteUrl();
      const { routeConsoleToLogger } = await import("@/lib/logger");
      routeConsoleToLogger();
    } catch (error) {
      console.error(error);
      process.exit(1);
    }
  }
}

// Every uncaught server error, with the request id the 500 page shows as its reference code
// (observability decision #29).
export const onRequestError: Instrumentation.onRequestError = async (
  error,
  request,
  context,
) => {
  if (process.env.NEXT_RUNTIME !== "nodejs") return;
  const { logger } = await import("@/lib/logger");
  const requestId = request.headers[REQUEST_ID_HEADER];
  logger.error(
    {
      request_id: Array.isArray(requestId) ? requestId[0] : requestId,
      method: request.method,
      // `path` carries the query string; the path alone, as proxy.ts logs a request.
      uri: request.path.split("?", 1)[0],
      route: context.routePath,
      route_type: context.routeType,
      digest: (error as { digest?: string }).digest,
      error,
    },
    "uncaught server error",
  );
};
