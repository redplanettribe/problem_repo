import { notFound } from "next/navigation";

// A page number as the site writes it: digits only, no sign, no leading zero.
const NUMBER = /^[1-9][0-9]*$/;

// The highest page the API takes; past it, no list has that many pages.
const LAST_PAGE_THE_API_TAKES = 2 ** 32 - 1;

/**
 * The page of a list a `pagina` in the query names: 1 when there is none, and the 404 page
 * when it is not a number from 1, so `?pagina=1` and no `pagina` are the same page and
 * anything else names none. The lists, a Public page, /buscar, the thread of a Post and the list of
 * a Member's own Comments read their `pagina` here.
 */
export function pageNumber(pagina: string | string[] | undefined): number {
  if (pagina === undefined) return 1;
  if (typeof pagina !== "string" || !NUMBER.test(pagina)) notFound();
  const page = Number(pagina);
  if (page > LAST_PAGE_THE_API_TAKES) notFound();
  return page;
}

/** The last page of a list of `total` items, `perPage` to a page: 1 when it is empty. */
export function lastPageOf({
  total,
  perPage,
}: {
  total: number;
  perPage: number;
}): number {
  return Math.max(1, Math.ceil(total / perPage));
}
