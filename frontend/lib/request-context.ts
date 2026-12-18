import { cookies, headers } from "next/headers";

import {
  CURRENT_LIST_HEADER,
  type CurrentList,
  currentListFromHeader,
} from "./current-list";
import { REQUEST_ID_HEADER } from "./request-id";
import {
  SEARCHED_WORDS_HEADER,
  searchedWordsFromHeader,
} from "./searched-words";

// The id proxy.ts gave the request being rendered, or undefined outside a request (headers()
// throws there), so an API call made outside a render still works, just without an id.
export async function currentRequestId(): Promise<string | undefined> {
  try {
    return (await headers()).get(REQUEST_ID_HEADER) ?? undefined;
  } catch {
    return undefined;
  }
}

// The words proxy.ts found in a request to /buscar, for the header's search box; an empty string
// on any other page, and outside a request.
export async function currentSearchedWords(): Promise<string> {
  try {
    return searchedWordsFromHeader(
      (await headers()).get(SEARCHED_WORDS_HEADER),
    );
  } catch {
    return "";
  }
}

// The list proxy.ts found the request to be, for the header to mark its link; undefined on any
// other page, and outside a request.
export async function currentList(): Promise<CurrentList | undefined> {
  try {
    return currentListFromHeader((await headers()).get(CURRENT_LIST_HEADER));
  } catch {
    return undefined;
  }
}

// The cookies the Rust API reads: a Member's session, and a login in progress (ADR 0011).
const SESSION_COOKIE = "__Host-session";
const LOGIN_COOKIE = "__Host-login";
const API_COOKIES = [SESSION_COOKIE, LOGIN_COOKIE];

// The cookies of the request being rendered, or undefined outside a request (cookies() throws
// there).
async function requestCookies() {
  try {
    return await cookies();
  } catch {
    return undefined;
  }
}

// The `Cookie` header an API call made while rendering carries: only the cookies the API
// reads, never the browser's whole header. Undefined when the request has none of them.
export async function apiCookieHeader(): Promise<string | undefined> {
  const jar = await requestCookies();
  const pairs = API_COOKIES.flatMap((name) => {
    const cookie = jar?.get(name);
    return cookie ? [`${name}=${cookie.value}`] : [];
  });
  return pairs.length > 0 ? pairs.join("; ") : undefined;
}

// Whether the request being rendered carries a session cookie at all. The API decides whether
// its session is still live.
export async function hasSessionCookie(): Promise<boolean> {
  return (await requestCookies())?.has(SESSION_COOKIE) ?? false;
}

// Whether the request being rendered carries a login cookie at all. The API decides whether it
// still names a login attempt.
export async function hasLoginCookie(): Promise<boolean> {
  return (await requestCookies())?.has(LOGIN_COOKIE) ?? false;
}
