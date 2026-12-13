// The words the header's search box holds. The root layout renders the header and cannot read
// the query string, so proxy.ts copies the words of a request to /buscar into a request header,
// the way it hands on the request id, and the header reads them back from the request context
// (spec #268, "The header's box"). The server-rendered HTML holds them with JavaScript off.

// The address of the results, and its one field: the header's box and /buscar's links agree here.
export const SEARCH_PATH = "/buscar";
export const SEARCH_FIELD = "q";

// The box's maxlength. The API cuts at the same length (domain::text::SEARCHED_WORDS_MAX), which
// stays the backstop for an address typed by hand.
export const SEARCHED_WORDS_MAX = 100;

// Internal to Node: proxy.ts drops any copy a client sent before setting its own.
export const SEARCHED_WORDS_HEADER = "x-searched-words";

// The words to put in the box for a request: on /buscar only, exactly what was typed, uncut, so
// the box shows a text over 100 characters as the person wrote it (spec #268). They are
// percent-encoded, since a header value holds no line break and no letter outside Latin-1.
export function searchedWordsHeaderValue(url: URL): string | undefined {
  if (url.pathname !== SEARCH_PATH) return undefined;
  const words = url.searchParams.get(SEARCH_FIELD);
  return words ? encodeURIComponent(words) : undefined;
}

// The words back from the header's value, which only proxy.ts writes; an empty string when there
// are none.
export function searchedWordsFromHeader(value: string | null): string {
  return value ? decodeURIComponent(value) : "";
}
