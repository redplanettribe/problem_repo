import { notFound, permanentRedirect } from "next/navigation";
import { cache } from "react";
import {
  type ListNarrowing,
  type ListOrder,
  type ProblemListPage,
  listProblems,
} from "@/lib/api/problems";
import type { VotedFrom } from "@/lib/api/votes";
import { lastPageOf, pageNumber } from "@/lib/page-number";

/**
 * Which list of Problems, or of Solutions, an address shows, apart from its page: the order, and
 * what narrows it, the slug of a Category and a Tag in its display form. Every link that keeps the list and
 * changes the page, the order or what narrows it is built from this, so each carries the rest.
 */
export type ListView = { order: ListOrder } & ListNarrowing;

/** The order an `orden` in the query names: by Votes for `votos`, and newest first for any other. */
export function listOrderOf(orden: string | string[] | undefined): ListOrder {
  return orden === "votos" ? "votes" : "newest";
}

/** Whether a Category or a Tag narrows a list, of Problems or of Solutions. */
export function isNarrowed(view: ListNarrowing): boolean {
  return view.category !== undefined || view.tag !== undefined;
}

// The list of every Problem, narrowed by a Category or a Tag or not (ADR 0026).
const PROBLEM_LIST_PATH = "/problemas";

/**
 * The address of page `page` of the list of Problems `view` names, narrowed by its Category and
 * its Tag, or all of it with neither, as the header, the row of Categories, the order links, the
 * page links and a Problem's own Categories and Tags write it. The Tag is in its display form,
 * encoded by URLSearchParams (a space is `+`). The newest first, which a view with no order is,
 * and page 1 are the address without `orden` and without `pagina`, so each page has one address.
 */
export function listPath(view: Partial<ListView> = {}, page = 1): string {
  return viewAddress(PROBLEM_LIST_PATH, view, page);
}

/**
 * The address of page `page` of `view` at `path`, for the lists of Problems and of Solutions, so
 * both write the same parameters in the same order.
 */
export function viewAddress(
  path: string,
  view: Partial<ListView>,
  page: number,
): string {
  const query = new URLSearchParams();
  if (view.category !== undefined) query.set("categoria", view.category);
  if (view.tag !== undefined) query.set("etiqueta", view.tag);
  if (view.order === "votes") query.set("orden", "votos");
  if (page > 1) query.set("pagina", String(page));
  const search = query.toString();
  return search === "" ? path : `${path}?${search}`;
}

/**
 * Page `page` of `view`, a list of either kind, as the pill of a card on it names it to the API,
 * which returns there.
 */
export function votedInList(view: ListView, page: number): VotedFrom {
  return {
    desde: view.order === "votes" ? "mas-votados" : "lista",
    ...(view.category !== undefined && { categoria: view.category }),
    ...(view.tag !== undefined && { etiqueta: view.tag }),
    ...(page > 1 && { pagina: String(page) }),
  };
}

/**
 * Page `page` of `view`, read once per request for the metadata and the page. What the API
 * answers 404 for (a Category it does not hold, a Tag no visible Problem carries) and a page
 * past the last are the 404 page, thrown before anything renders, as /buscar's is; an empty
 * list has its one page.
 */
export function listAt(view: ListView, page: number): Promise<ProblemListPage> {
  // React's cache tells its arguments apart by identity, so the view goes in as its fields.
  return readListOnce(view.order, page, view.category, view.tag);
}

const readListOnce = cache(
  async (
    order: ListOrder,
    page: number,
    category: string | undefined,
    tag: string | undefined,
  ): Promise<ProblemListPage> => {
    const list = await listProblems(order, page, { category, tag });
    if (list === null || page > lastPageOf(list)) notFound();
    return list;
  },
);

type Query = Record<string, string | string[] | undefined>;

/**
 * Sends an old address of the list of Problems on to its place: that list was at `/`, by Votes at
 * `?orden=votos` and on a later page at `?pagina=<n>`, until the home page took `/` (spec #402).
 * The two parameters go along as they came, so /problemas answers what they name, the 404 page
 * included. With neither, the address is the home page's and nothing happens.
 */
export function redirectOldListAddress(query: Query): void {
  const parameters = new URLSearchParams();
  for (const name of ["orden", "pagina"]) {
    for (const value of [query[name] ?? []].flat()) {
      parameters.append(name, value);
    }
  }
  if (parameters.size > 0) {
    permanentRedirect(`${PROBLEM_LIST_PATH}?${parameters}`);
  }
}

/**
 * The view and the page an address at /problemas names, and that page of the list, narrowed or
 * not. A `categoria` or an `etiqueta` given twice, or empty, names nothing a list is narrowed by,
 * and is the 404 page.
 *
 * The view it answers names the Tag as the API displays it, whatever spelling was asked for,
 * so every link the page writes carries the display form.
 */
export async function listOf(query: Query): Promise<{
  view: ListView;
  page: number;
  list: ProblemListPage;
}> {
  const order = listOrderOf(query.orden);
  const page = pageNumber(query.pagina);
  const list = await listAt(
    {
      order,
      category: oneValue(query.categoria),
      tag: oneValue(query.etiqueta),
    },
    page,
  );
  return { view: { order, ...narrowingOf(list) }, page, list };
}

/** What narrows a list the API answered, of Problems or of Solutions, as its links carry it. */
export function narrowingOf(list: {
  category: { slug: string } | null;
  tag: string | null;
}): ListNarrowing {
  return { category: list.category?.slug, tag: list.tag ?? undefined };
}

/**
 * The one value of a parameter that narrows a list, or undefined when it is absent. Given twice,
 * or empty, it names nothing a list is narrowed by, and is the 404 page.
 */
export function oneValue(
  value: string | string[] | undefined,
): string | undefined {
  if (value === undefined) return undefined;
  if (typeof value !== "string" || value === "") notFound();
  return value;
}
