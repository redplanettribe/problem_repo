import { cookies, headers } from "next/headers";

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

// The cookies the Rust API reads: a Member's session, and a login in progress (ADR 0011).
const SESSION_COOKIE = "__Host-session";
const API_COOKIES = [SESSION_COOKIE, "__Host-login"];

// The `Cookie` header an API call made while rendering carries: only the cookies the API
// reads, never the browser's whole header. Undefined when the request has none of them, and
// outside a request (cookies() throws there).
export async function apiCookieHeader(): Promise<string | undefined> {
  try {
    const jar = await cookies();
    const pairs = API_COOKIES.flatMap((name) => {
      const cookie = jar.get(name);
      return cookie ? [`${name}=${cookie.value}`] : [];
    });
    return pairs.length > 0 ? pairs.join("; ") : undefined;
  } catch {
    return undefined;
  }
}

// Whether the request being rendered carries a session cookie at all. The API decides whether
// its session is still live.
export async function hasSessionCookie(): Promise<boolean> {
  try {
    return (await cookies()).has(SESSION_COOKIE);
  } catch {
    return false;
  }
}
