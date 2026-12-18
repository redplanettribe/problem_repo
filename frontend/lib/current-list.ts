import { isKeyOf } from "./is-key-of";

// Which of the site's two lists the page being rendered is, for the header to mark its link as
// the current page. The root layout renders the header and cannot read the address, so proxy.ts
// names the list in a request header, as it copies the words searched (searched-words.ts), and
// the header reads it back from the request context (spec #383, "The current page").

export type CurrentList = "problems" | "solutions";

// Internal to Node: proxy.ts drops any copy a client sent before setting its own.
export const CURRENT_LIST_HEADER = "x-current-list";

// The list of Problems is `/` and, narrowed by a Category or a Tag, /problemas on any page of it;
// the list of Solutions is /soluciones, narrowed or not. The page of one Problem or one Solution
// is below these paths and is neither, as is every other page, /buscar included. The paths are
// written here, not imported from the lists' address modules, which proxy.ts must not load.
const LIST_PATHS: Record<string, CurrentList> = {
  "/": "problems",
  "/problemas": "problems",
  "/soluciones": "solutions",
};

// The list a request's path names, or undefined for any other page.
export function currentListOf(pathname: string): CurrentList | undefined {
  return isKeyOf(LIST_PATHS, pathname) ? LIST_PATHS[pathname] : undefined;
}

// The list back from the header's value, which only proxy.ts writes; undefined when there is
// none.
export function currentListFromHeader(
  value: string | null,
): CurrentList | undefined {
  return value === "problems" || value === "solutions" ? value : undefined;
}
