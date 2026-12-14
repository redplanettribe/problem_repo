import { notFound } from "next/navigation";
import { cache } from "react";
import {
  type ListOrder,
  type ProblemListPage,
  listProblems,
} from "@/lib/api/problems";
import { lastPageOf, pageNumber } from "@/lib/page-number";

/**
 * Which list of Problems an address shows, apart from its page: the order today. Every link
 * that keeps the list and changes the page or the order is built from this, so what narrows
 * a list later joins it here and the links carry it without being rewritten.
 */
export type ListView = { order: ListOrder };

/** The order an `orden` in the query names: by Votes for `votos`, and newest first for any other. */
export function listOrderOf(orden: string | string[] | undefined): ListOrder {
  return orden === "votos" ? "votes" : "newest";
}

/**
 * The address of page `page` of `view`, as the order links and the page links write it: the
 * newest first and page 1 are the address without `orden` and without `pagina`, so each page
 * has one address.
 */
export function listPath(view: ListView, page = 1): string {
  const query = new URLSearchParams();
  if (view.order === "votes") query.set("orden", "votos");
  if (page > 1) query.set("pagina", String(page));
  const search = query.toString();
  return search === "" ? "/" : `/?${search}`;
}

// The address of the list narrowed by a Category or a Tag (ADR 0026); the home list is `/`.
const NARROWED_LIST_PATH = "/problemas";

/**
 * The list narrowed by what `narrowing` names: the slug of a Category, or a Tag in its display
 * form, which `?etiqueta=` matches folded. A link from a Problem to its Category's or Tag's
 * list starts that list afresh, with no order or page, so it needs no `ListView`; it is built
 * here so a Tag with a space or an accent is always encoded the one way.
 */
export function narrowedListPath(
  narrowing: { category: string } | { tag: string },
): string {
  const query = new URLSearchParams(
    "category" in narrowing
      ? { categoria: narrowing.category }
      : { etiqueta: narrowing.tag },
  );
  return `${NARROWED_LIST_PATH}?${query}`;
}

/**
 * Page `page` of `view`, read once per request for the metadata and the page. A page past the
 * last is the 404 page, thrown before anything renders, as /buscar's is; an empty list has its
 * one page.
 */
export function listAt(view: ListView, page: number): Promise<ProblemListPage> {
  // React's cache tells its arguments apart by identity, so the view goes in as its fields.
  return readListOnce(view.order, page);
}

const readListOnce = cache(
  async (order: ListOrder, page: number): Promise<ProblemListPage> => {
    const list = await listProblems(order, page);
    if (page > lastPageOf(list)) notFound();
    return list;
  },
);

/** The view and the page an address's query names, and that page of the list. */
export async function listOf(
  query: Record<string, string | string[] | undefined>,
): Promise<{ view: ListView; page: number; list: ProblemListPage }> {
  const view = { order: listOrderOf(query.orden) };
  const page = pageNumber(query.pagina);
  return { view, page, list: await listAt(view, page) };
}
