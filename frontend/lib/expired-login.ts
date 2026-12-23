import type { LoginPageError } from "./api/members";

const EXPIRED: LoginPageError = "caducado";

/**
 * The login page, told that the Pending login expired, where the pages that come after it send a
 * person who took more than the hour they had.
 */
export const EXPIRED_LOGIN_PAGE = `/entrar?error=${EXPIRED}`;
