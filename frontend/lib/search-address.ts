import { notFound } from "next/navigation";
import { cache } from "react";
import { type ProblemSearchResults, searchProblems } from "@/lib/api/problems";
import { lastPageOf } from "@/lib/page-number";
import { SEARCH_FIELD, SEARCH_PATH } from "@/lib/searched-words";

/**
 * The address of page `page` of the results for `words`, as the page links write it: page 1
 * is the address without `pagina`, as the box sends it.
 */
export function searchPath(words: string, page = 1): string {
  const query = new URLSearchParams({ [SEARCH_FIELD]: words });
  if (page > 1) query.set("pagina", String(page));
  return `${SEARCH_PATH}?${query}`;
}

/**
 * The words of a `q` in the query: the first when the address repeats it, as proxy.ts reads
 * them for the header's box, and none when there is no `q`.
 */
export function searchedWordsOf(q: string | string[] | undefined): string {
  return (Array.isArray(q) ? q[0] : q) ?? "";
}

/**
 * Page `page` of a search for `words`, read once per request for the metadata and the page. A
 * page past the last is the 404 page, thrown before anything renders, as a Public page's is.
 * Similar Problems are one page with no page links, so any page after the first is past it.
 */
export const searchAt = cache(
  async (words: string, page: number): Promise<ProblemSearchResults> => {
    const results = await searchProblems(words, page);
    if (page > lastSearchPage(results)) notFound();
    return results;
  },
);

/** The last page of exact matches: 1 when there are none, as with similar Problems. */
export function lastSearchPage(results: ProblemSearchResults): number {
  return results.similar ? 1 : lastPageOf(results);
}
