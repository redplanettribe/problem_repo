import { notFound } from "next/navigation";
import { cache } from "react";
import {
  type ListOrder,
  type ProblemListPage,
  listProblems,
} from "@/lib/api/problems";
import { lastPageOf } from "@/lib/page-number";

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

/**
 * Page `page` of the list in `order`, read once per request for the metadata and the page. A
 * page past the last is the 404 page, thrown before anything renders, as /buscar's is; an
 * empty list has its one page.
 */
export const listAt = cache(
  async (order: ListOrder, page: number): Promise<ProblemListPage> => {
    const list = await listProblems(order, page);
    if (page > lastPageOf(list)) notFound();
    return list;
  },
);
