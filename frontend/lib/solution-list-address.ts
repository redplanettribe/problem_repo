import { notFound } from "next/navigation";
import { cache } from "react";
import { type SolutionListPage, listSolutions } from "@/lib/api/solutions";
import { oneValue } from "@/lib/list-address";
import { lastPageOf, pageNumber } from "@/lib/page-number";

// The list of every Solution (ADR 0027), narrowed by a Category at ?categoria=<slug>. It has no
// order but the newest first, and its page does not read a Tag yet, though a Solution's Tags link to
// it at ?etiqueta=<tag>: until it does, such a link shows the whole list.
const SOLUTION_LIST_PATH = "/soluciones";

/**
 * The address of page `page` of the list of Solutions narrowed by the Category whose slug is
 * `category`, or of all of it for undefined, as the header, the row of Categories, the page
 * links and the sitemap write it. Page 1 is the address without `pagina`, so each page has one
 * address.
 */
export function solutionListPath(category?: string, page = 1): string {
  const query = new URLSearchParams();
  if (category !== undefined) query.set("categoria", category);
  if (page > 1) query.set("pagina", String(page));
  const search = query.toString();
  return search === "" ? SOLUTION_LIST_PATH : `${SOLUTION_LIST_PATH}?${search}`;
}

/**
 * The list of Solutions narrowed by what `narrowing` names, which a Solution's Categories and Tags
 * link to, as `narrowedListPath` is a Problem's.
 */
export function narrowedSolutionListPath(
  narrowing: { category: string } | { tag: string },
): string {
  if ("category" in narrowing) return solutionListPath(narrowing.category);
  const query = new URLSearchParams({ etiqueta: narrowing.tag });
  return `${SOLUTION_LIST_PATH}?${query.toString()}`;
}

/**
 * Page `page` of the list, read once per request for the metadata and the page. A Category the
 * API does not hold and a page past the last are the 404 page, thrown before anything renders,
 * as the list of Problems' are; an empty list has its one page.
 */
const solutionListAt = cache(
  async (
    page: number,
    category: string | undefined,
  ): Promise<SolutionListPage> => {
    const list = await listSolutions(page, category);
    if (list === null || page > lastPageOf(list)) notFound();
    return list;
  },
);

type Query = Record<string, string | string[] | undefined>;

/**
 * The Category and the page an address at /soluciones names, and that page of the list. A
 * `categoria` given twice, or empty, names no Category, and is the 404 page, as on /problemas;
 * any other parameter, such as an `orden` or an `etiqueta`, narrows nothing and is ignored.
 */
export async function solutionListOf(query: Query): Promise<{
  category: string | undefined;
  page: number;
  list: SolutionListPage;
}> {
  const page = pageNumber(query.pagina);
  const list = await solutionListAt(page, oneValue(query.categoria));
  return { category: list.category?.slug, page, list };
}
