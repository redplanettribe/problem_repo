import { notFound } from "next/navigation";
import { cache } from "react";
import type { ListNarrowing } from "@/lib/api/problems";
import { type SolutionListPage, listSolutions } from "@/lib/api/solutions";
import { oneValue } from "@/lib/list-address";
import { lastPageOf, pageNumber } from "@/lib/page-number";

// The list of every Solution (ADR 0027), narrowed or not. It has no order but the newest first yet.
const SOLUTION_LIST_PATH = "/soluciones";

/**
 * The address of page `page` of the list of Solutions narrowed by the Category and the Tag
 * `narrowing` names, or of all of it with neither, as the header, the row of Categories, the page
 * links, the sitemap and a Solution's own Categories and Tags write it. The Tag is encoded as in
 * `listPath`. Page 1 is the address without `pagina`, so each page has one address.
 */
export function solutionListPath(
  narrowing: ListNarrowing = {},
  page = 1,
): string {
  const query = new URLSearchParams();
  if (narrowing.category !== undefined) {
    query.set("categoria", narrowing.category);
  }
  if (narrowing.tag !== undefined) query.set("etiqueta", narrowing.tag);
  if (page > 1) query.set("pagina", String(page));
  const search = query.toString();
  return search === "" ? SOLUTION_LIST_PATH : `${SOLUTION_LIST_PATH}?${search}`;
}

/**
 * Page `page` of the list, read once per request for the metadata and the page. What the API
 * answers 404 for (a Category it does not hold, a Tag no visible Solution carries) and a page
 * past the last are the 404 page, thrown before anything renders, as the list of Problems' are;
 * an empty list has its one page.
 */
const solutionListAt = cache(
  // React's cache tells its arguments apart by identity, so the narrowing comes as its fields.
  async (
    page: number,
    category: string | undefined,
    tag: string | undefined,
  ): Promise<SolutionListPage> => {
    const list = await listSolutions(page, { category, tag });
    if (list === null || page > lastPageOf(list)) notFound();
    return list;
  },
);

type Query = Record<string, string | string[] | undefined>;

/**
 * What narrows the list an address at /soluciones names, its page, and that page of the list. A
 * `categoria` or an `etiqueta` given twice, or empty, names nothing a list is narrowed by, and is
 * the 404 page, as on /problemas; an `orden` is ignored.
 *
 * The view it answers names the Tag as the API displays it, whatever spelling was asked for, so
 * every link the page writes carries the display form.
 */
export async function solutionListOf(query: Query): Promise<{
  view: ListNarrowing;
  page: number;
  list: SolutionListPage;
}> {
  const page = pageNumber(query.pagina);
  const list = await solutionListAt(
    page,
    oneValue(query.categoria),
    oneValue(query.etiqueta),
  );
  const view = { category: list.category?.slug, tag: list.tag ?? undefined };
  return { view, page, list };
}
