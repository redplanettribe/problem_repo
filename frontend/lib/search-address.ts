import { notFound } from "next/navigation";
import { cache } from "react";
import { type ProblemSearchResults, searchProblems } from "@/lib/api/problems";
import {
  type SolutionSearchResults,
  searchSolutions,
} from "@/lib/api/solutions";
import { lastPageOf } from "@/lib/page-number";
import { SEARCH_FIELD, SEARCH_PATH } from "@/lib/searched-words";

/** The two kinds a search finds, each listed and paged on its own. */
export type SearchKind = "problems" | "solutions";

/** What a search found of one kind: a page of it, the words as cleaned, and whether similar. */
export type KindResults =
  | { kind: "problems"; results: ProblemSearchResults }
  | { kind: "solutions"; results: SolutionSearchResults };

// The `tipo` of the address for each kind, in the site's Spanish, as /soluciones is.
const KIND_PARAMETER = "tipo";
const KIND_VALUES: Record<SearchKind, string> = {
  problems: "problemas",
  solutions: "soluciones",
};

/**
 * The kind a `tipo` in the query names, or none when there is none or it names no kind: the page
 * then opens on the kind its results choose, as an unknown `orden` is the home list's default.
 */
export function searchKindOf(
  tipo: string | string[] | undefined,
): SearchKind | undefined {
  if (tipo === KIND_VALUES.problems) return "problems";
  if (tipo === KIND_VALUES.solutions) return "solutions";
  return undefined;
}

/**
 * The address of page `page` of the results of kind `kind` for `words`, as the line of counts and
 * the page links write it, always with its `tipo`, so page 2 of the kind a search opened on stays
 * that kind; page 1 is the address without `pagina`. The box sends no `tipo`, so a new search
 * opens by its results.
 */
export function searchPath(words: string, kind: SearchKind, page = 1): string {
  const query = new URLSearchParams({
    [SEARCH_FIELD]: words,
    [KIND_PARAMETER]: KIND_VALUES[kind],
  });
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
 * Page `page` of a search of Problems for `words`, read once per request for the metadata and the
 * page. A page past the last is the 404 page, thrown before anything renders, as a Public page's
 * is. Similar results are one page with no page links, so any page after the first is past it.
 */
export const searchProblemsAt = cache(
  async (words: string, page: number): Promise<ProblemSearchResults> =>
    upToTheLastPage(await searchProblems(words, page), page),
);

/** Page `page` of a search of Solutions for `words`, by the rules of `searchProblemsAt`. */
export const searchSolutionsAt = cache(
  async (words: string, page: number): Promise<SolutionSearchResults> =>
    upToTheLastPage(await searchSolutions(words, page), page),
);

/** Page `page` of a search of kind `kind` for `words`, by the rules of `searchProblemsAt`. */
export async function searchAt(
  words: string,
  kind: SearchKind,
  page: number,
): Promise<KindResults> {
  return kind === "problems"
    ? { kind, results: await searchProblemsAt(words, page) }
    : { kind, results: await searchSolutionsAt(words, page) };
}

/** What the paging of either kind's results reads: whether similar, how many and how many a page. */
type SearchPaging = Pick<
  ProblemSearchResults & SolutionSearchResults,
  "similar" | "total" | "perPage"
>;

function upToTheLastPage<Results extends SearchPaging>(
  results: Results,
  page: number,
): Results {
  if (page > lastSearchPage(results)) notFound();
  return results;
}

/** The last page of exact matches: 1 when there are none, as with similar results. */
export function lastSearchPage(results: SearchPaging): number {
  return results.similar ? 1 : lastPageOf(results);
}

/** How many of a kind match exactly: similar results are not matches, so 0. */
export function exactMatches(results: SearchPaging): number {
  return results.similar ? 0 : results.total;
}
