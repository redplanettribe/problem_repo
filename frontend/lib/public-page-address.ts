import { notFound, permanentRedirect } from "next/navigation";
import { cache } from "react";
import {
  type PublicPage,
  publicPagePath,
  readPublicPage,
} from "@/lib/api/problems";

// A page number as the site writes it: digits only, no sign, no leading zero.
const NUMBER = /^[1-9][0-9]*$/;

// The highest page the API takes; past it, no Member has that many pages.
const LAST_PAGE_THE_API_TAKES = 2 ** 32 - 1;

/**
 * The page of a list a `pagina` in the query names: 1 when there is none, and the 404 page
 * when it is not a number from 1, so `?pagina=1` and no `pagina` are the same page and
 * anything else names none.
 */
export function pageNumber(pagina: string | string[] | undefined): number {
  if (pagina === undefined) return 1;
  if (typeof pagina !== "string" || !NUMBER.test(pagina)) notFound();
  const page = Number(pagina);
  if (page > LAST_PAGE_THE_API_TAKES) notFound();
  return page;
}

/**
 * The Public page an address segment names, at page `page`, read once per request for the
 * metadata and the page.
 *
 * The API takes the Username in any spelling and answers its folded form, which is the page's
 * one address (ADR 0013, 0021): any other spelling redirects there with a 308, keeping the page
 * number, as a Problem's page redirects an old slug. No Member with that Username, as once they
 * left the site, and a page past the last are the 404 page; a Member who posted nothing has one
 * page, empty. Both are thrown before anything renders, so they are the response's real status.
 */
export async function publicPageAt(
  segment: string,
  page: number,
): Promise<PublicPage> {
  return readPublicPageOnce(decoded(segment), page);
}

const readPublicPageOnce = cache(
  async (username: string, page: number): Promise<PublicPage> => {
    const publicPage = await readPublicPage(username, page);
    if (!publicPage) notFound();
    if (username !== publicPage.usernameFolded) {
      permanentRedirect(publicPagePath(publicPage.usernameFolded, page));
    }
    if (page > lastPage(publicPage)) notFound();
    return publicPage;
  },
);

// Next.js hands a segment holding a character outside ASCII to the page still percent-encoded,
// and the same segment to `generateMetadata` decoded, so both are decoded here, which leaves a
// decoded one as it is: the two must ask for the same Username. A segment that cannot be
// decoded names no Member. A Username holds no `%`, so decoding one twice changes nothing.
function decoded(segment: string): string {
  try {
    return decodeURIComponent(segment);
  } catch {
    notFound();
  }
}

/** The last page of a Public page's list: 1 when it is empty, which still has its one page. */
export function lastPage({ problems }: PublicPage): number {
  return Math.max(1, Math.ceil(problems.total / problems.perPage));
}
