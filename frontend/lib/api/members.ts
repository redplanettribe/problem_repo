import { cache } from "react";

import type { components } from "../api-types";
import { hasSessionCookie } from "../request-context";
import { api } from "./client";

export type CurrentMember = components["schemas"]["CurrentMember"];

/**
 * The Member who is logged in, or null when nobody is.
 *
 * Cached for the request being rendered, so the layout and a page that both ask cost one call.
 * A session that has ended answers null like no session at all: the page renders logged out,
 * never an error. Any other failure throws, so the error page renders rather than a page that
 * claims the Member is logged out.
 */
export const currentMember = cache(async (): Promise<CurrentMember | null> => {
  // Without the cookie the API can only answer 401, so a visitor's render skips the call.
  if (!(await hasSessionCookie())) return null;
  const { data, response } = await api.GET("/api/v1/me", {
    cache: "no-store",
  });
  if (data) return data;
  if (response.status === 401) return null;
  throw new Error(`Reading the current Member answered ${response.status}`);
});
