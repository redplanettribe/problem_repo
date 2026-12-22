import { cache } from "react";

import type { components, paths } from "../api-types";
import { hasLoginCookie, hasSessionCookie } from "../request-context";

import { api } from "./client";

// Whether the browser whose request is being rendered was in the middle of logging in: it
// carries a login cookie. When `loginAttempt()` is null all the same, what the cookie named is
// gone: the person took too long.
export { hasLoginCookie as wasLoggingIn };

export type CurrentMember = components["schemas"]["CurrentMember"];
export type LoginAttempt = components["schemas"]["LoginAttempt"];

// Where a form posts to ask for a Login code. The browser itself makes that request, to a path
// of the site which Next forwards to the API (ADR 0003), so it is not a call made from here;
// typing it as a path of the contract makes a renamed route a type error.
export const SEND_LOGIN_CODE_PATH = "/api/v1/login/codes" satisfies keyof paths;

// Where the form on the code page posts the Login code a person typed, on the same terms.
export const CHECK_LOGIN_CODE_PATH =
  "/api/v1/login/attempt/code" satisfies keyof paths;

// Where the form on the Username page posts to turn a Pending login into a Member, and where
// its "Cancelar" posts to have the Pending login deleted, on the same terms.
export const BECOME_MEMBER_PATH = "/api/v1/members" satisfies keyof paths;
export const CANCEL_PENDING_LOGIN_PATH =
  "/api/v1/login/attempt/cancel" satisfies keyof paths;

// Where "Aceptar y seguir" posts to record that the Member who is logged in accepts the Privacy
// notice in force, on the same terms.
export const ACCEPT_PRIVACY_NOTICE_PATH =
  "/api/v1/me/consent" satisfies keyof paths;

// Where "Sí, dejar el sitio" posts to have the Member who is logged in erased, on the same terms.
export const LEAVE_THE_SITE_PATH = "/api/v1/me/leave" satisfies keyof paths;

// Where "Salir" in the site header posts to log the Member out, on the same terms.
export const LOG_OUT_PATH = "/api/v1/session/logout" satisfies keyof paths;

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

/**
 * The login attempt of the browser whose request is being rendered, or null when it has none:
 * it never asked for a Login code, it has since asked for another, or it logged in with it.
 * An attempt whose code has run out is still answered, and says so, and so does one that is a
 * Pending login: the person proved the address and has yet to pick a Username.
 *
 * Any failure other than "no attempt" throws, so the error page renders rather than a page that
 * sends the person back to ask for a code they already have.
 */
export async function loginAttempt(): Promise<LoginAttempt | null> {
  // Without the cookie the API can only answer 404, so the render skips the call.
  if (!(await hasLoginCookie())) return null;
  const { data, response } = await api.GET("/api/v1/login/attempt", {
    cache: "no-store",
  });
  if (data) return data;
  if (response.status === 404) return null;
  throw new Error(`Reading the login attempt answered ${response.status}`);
}

// Where the form on /perfil posts the file that sets the Member's Avatar, a multipart body the
// browser itself sends, and where "Quitar la foto" posts, on the same terms.
export const SET_AVATAR_PATH = "/api/v1/me/avatar" satisfies keyof paths;
export const REMOVE_AVATAR_PATH =
  "/api/v1/me/avatar/remove" satisfies keyof paths;

// An Avatar's file. The browser itself fetches it, at a path of the site which Next forwards to
// the API (ADR 0003), so a changed or removed Avatar stops showing at once.
const AVATAR_PATH = "/api/v1/avatars/{file}" satisfies keyof paths;

/** The address of the Avatar with the key `key`, the 256 px square the pages show small. */
export function avatarPath(key: string): string {
  return AVATAR_PATH.replace("{file}", `${key}.jpg`);
}

/** The outcome codes the API sends a form of /perfil back to it with, as `error` and `aviso`. */
export type ProfilePageError = components["schemas"]["ProfilePageError"];
export type ProfilePageNotice = components["schemas"]["ProfilePageNotice"];

/** The outcome codes of the login, code, Username and re-consent pages, as `error` and `aviso`. */
export type LoginPageError = components["schemas"]["LoginPageError"];
export type LoginCodePageError = components["schemas"]["LoginCodePageError"];
export type LoginCodePageNotice = components["schemas"]["LoginCodePageNotice"];
export type UsernamePageError = components["schemas"]["UsernamePageError"];
export type ConsentPageError = components["schemas"]["ConsentPageError"];

/** Why setting an Avatar would be refused now, as the logged-in Member's read says. */
export type AvatarSettingRefusal =
  components["schemas"]["AvatarSettingRefusal"];
