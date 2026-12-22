import { notFound } from "next/navigation";
import { cache } from "react";
import type { ListOrder } from "@/lib/api/problems";
import { type SolutionListPage, listSolutions } from "@/lib/api/solutions";
import type { VotedFrom } from "@/lib/api/votes";
import {
  type ListView,
  listOrderOf,
  narrowingOf,
  oneValue,
  viewAddress,
} from "@/lib/list-address";
import { lastPageOf, pageNumber } from "@/lib/page-number";

// The list of every Solution (ADR 0027), narrowed or not, in either order.
const SOLUTION_LIST_PATH = "/soluciones";

/**
 * The address of page `page` of the list of Solutions `view` names, narrowed by its Category and
 * its Tag, or all of it with neither, as the header, the row of Categories, the order and page
 * links, the sitemap and a Solution's own Categories and Tags write it. The Tag is encoded as in
 * `listPath`. The newest first, which a view with no order is, and page 1 are the address without
 * `orden` and without `pagina`, so each page has one address.
 */
export function solutionListPath(
  view: Partial<ListView> = {},
  page = 1,
): string {
  return viewAddress(SOLUTION_LIST_PATH, view, page);
}

/** Page `page` of `view`, as the pill of a card on it names it to the API, which returns there. */
export function votedInSolutionList(view: ListView, page: number): VotedFrom {
  return {
    desde: view.order === "votes" ? "mas-votados" : "lista",
    ...(view.category !== undefined && { categoria: view.category }),
    ...(view.tag !== undefined && { etiqueta: view.tag }),
    ...(page > 1 && { pagina: String(page) }),
  };
}

/**
 * Page `page` of the list, read once per request for the metadata and the page. What the API
 * answers 404 for (a Category it does not hold, a Tag no visible Solution carries) and a page
 * past the last are the 404 page, thrown before anything renders, as the list of Problems' are;
 * an empty list has its one page.
 */
const solutionListAt = cache(
  // React's cache tells its arguments apart by identity, so the view comes as its fields.
  async (
    order: ListOrder,
    page: number,
    category: string | undefined,
    tag: string | undefined,
  ): Promise<SolutionListPage> => {
    const list = await listSolutions(order, page, { category, tag });
    if (list === null || page > lastPageOf(list)) notFound();
    return list;
  },
);

type Query = Record<string, string | string[] | undefined>;

/**
 * The view and the page an address at /soluciones names, and that page of the list. A `categoria`
 * or an `etiqueta` given twice, or empty, names nothing a list is narrowed by, and is the 404 page,
 * as on /problemas; an `orden` that names no order is the newest first, as there.
 *
 * The view it answers names the Tag as the API displays it, whatever spelling was asked for, so
 * every link the page writes carries the display form.
 */
export async function solutionListOf(query: Query): Promise<{
  view: ListView;
  page: number;
  list: SolutionListPage;
}> {
  const order = listOrderOf(query.orden);
  const page = pageNumber(query.pagina);
  const list = await solutionListAt(
    order,
    page,
    oneValue(query.categoria),
    oneValue(query.etiqueta),
  );
  return { view: { order, ...narrowingOf(list) }, page, list };
}
