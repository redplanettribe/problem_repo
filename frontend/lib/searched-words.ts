// The words the header's search box holds. The root layout renders the header and cannot read
// the query string, so proxy.ts copies the words of a request to /buscar into a request header,
// the way it hands on the request id, and the header reads them back from the request context
// (spec #268, "The header's box"). The server-rendered HTML holds them with JavaScript off.

// Where the header's box sends its words, as `q`.
export const SEARCH_PATH = "/buscar";
export const SEARCH_FIELD = "q";

// The box's maxlength, and the API's own cut (domain::text::SEARCHED_WORDS_MAX).
export const SEARCHED_WORDS_MAX = 100;

// Internal to Node: proxy.ts drops any copy a client sent before setting its own.
export const SEARCHED_WORDS_HEADER = "x-searched-words";

// The words to put in the box for a request: what was typed, on /buscar only, cut to the box's
// maxlength so an address longer than the box allows cannot swell the request header. They are
// percent-encoded, since a header value holds no line break and no letter outside Latin-1.
export function searchedWordsHeaderValue(url: URL): string | undefined {
  if (url.pathname !== SEARCH_PATH) return undefined;
  const words = url.searchParams.get(SEARCH_FIELD);
  if (!words) return undefined;
  return encodeURIComponent(
    Array.from(words).slice(0, SEARCHED_WORDS_MAX).join(""),
  );
}

// The words back from the header's value; an empty string when there are none, or when the value
// was not written by searchedWordsHeaderValue.
export function searchedWordsFromHeader(value: string | null): string {
  if (!value) return "";
  try {
    return decodeURIComponent(value);
  } catch {
    return "";
  }
}
